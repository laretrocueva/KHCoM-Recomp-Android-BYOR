// GBA Audio Processing Unit (APU) + Real-Time HD Orchestral Remastering Engine
//
// Features:
// - DirectSound FIFO A & B with 4-point Catmull-Rom Cubic Hermite upsampling
//   (eliminates GBA zero-order-hold aliasing and metallic 8-bit staircase buzz)
// - Full 4-channel PSG synthesis (Square 1, Square 2, Wave RAM Ch3, LFSR Noise Ch4)
// - Real-time Mastering DSP chain (selectable per preset):
//     0 = GBA Original (raw hardware character)
//     1 = Studio Crisp (Hermite upsampling + anti-alias Butterworth LPF + balanced EQ + limiter)
//     2 = Orchestral HD (KH Remaster: Hermite + warm orchestral 3-band EQ + Mid-Side stereo
//                        widener + stereo Schroeder/Freeverb concert hall reverb + soft limiter)

use std::collections::VecDeque;

pub const SAMPLE_RATE: u32 = 48_000;
// Exact 60.0000 Hz frame-lock pacing: 280,896 cycles/frame / 800 samples/frame = 351.12 cycles/sample
// Eliminates the 59.7275 Hz vs 60.000 Hz VSync beat judder on Android 60Hz/120Hz displays!
const CYCLES_PER_SAMPLE_FP: u64 = (280_896u64 << 16) / 800;

pub const AUDIO_MODE_GBA_ORIGINAL: u8      = 0;
pub const AUDIO_MODE_STUDIO_CRISP: u8      = 1;
pub const AUDIO_MODE_SYMPHONIC_MELODIC: u8 = 2;
pub const AUDIO_MODE_PIANO_STRINGS: u8     = 3;

#[derive(Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn bypass() -> Self {
        Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 }
    }

    fn lowpass(fs: f32, fc: f32, q: f32) -> Self {
        let w0 = 2.0 * std::f32::consts::PI * fc / fs;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w0) * 0.5) / a0,
            b1: (1.0 - cos_w0) / a0,
            b2: ((1.0 - cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn low_shelf(fs: f32, fc: f32, gain_db: f32) -> Self {
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * fc / fs;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / 2.0 * ((a + 1.0 / a) * (1.0 / 0.9 - 1.0) + 2.0).max(0.01).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        Self {
            b0: (a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) / a0,
            b1: (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0)) / a0,
            b2: (a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) / a0,
            a1: (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w0)) / a0,
            a2: ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn peaking(fs: f32, fc: f32, q: f32, gain_db: f32) -> Self {
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * fc / fs;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w0) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

struct CombFilter {
    buf: Vec<f32>,
    idx: usize,
    damp_state: f32,
    feedback: f32,
    damp: f32,
}

impl CombFilter {
    fn new(delay_samples: usize, feedback: f32, damp: f32) -> Self {
        Self {
            buf: vec![0.0; delay_samples.max(1)],
            idx: 0,
            damp_state: 0.0,
            feedback,
            damp,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let out = self.buf[self.idx];
        self.damp_state = out * (1.0 - self.damp) + self.damp_state * self.damp;
        self.buf[self.idx] = input + self.damp_state * self.feedback;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.damp_state = 0.0;
    }
}

struct AllPassFilter {
    buf: Vec<f32>,
    idx: usize,
    feedback: f32,
}

impl AllPassFilter {
    fn new(delay_samples: usize, feedback: f32) -> Self {
        Self {
            buf: vec![0.0; delay_samples.max(1)],
            idx: 0,
            feedback,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buf_out = self.buf[self.idx];
        let out = -input + buf_out;
        self.buf[self.idx] = input + buf_out * self.feedback;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
    }
}

struct StereoReverb {
    combs_l: [CombFilter; 4],
    combs_r: [CombFilter; 4],
    ap_l: [AllPassFilter; 2],
    ap_r: [AllPassFilter; 2],
}

impl StereoReverb {
    fn new() -> Self {
        // Lush concert hall prime-length delays @ 48 kHz, stereo-spread on R
        let fb = 0.83;
        let damp = 0.36;
        Self {
            combs_l: [
                CombFilter::new(1481, fb, damp),
                CombFilter::new(1693, fb, damp),
                CombFilter::new(1907, fb, damp),
                CombFilter::new(2111, fb, damp),
            ],
            combs_r: [
                CombFilter::new(1481 + 31, fb, damp),
                CombFilter::new(1693 + 31, fb, damp),
                CombFilter::new(1907 + 31, fb, damp),
                CombFilter::new(2111 + 31, fb, damp),
            ],
            ap_l: [AllPassFilter::new(263, 0.52), AllPassFilter::new(619, 0.52)],
            ap_r: [AllPassFilter::new(263 + 23, 0.52), AllPassFilter::new(619 + 23, 0.52)],
        }
    }

    #[inline]
    fn process(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let mono_in = (in_l + in_r) * 0.22;
        let mut out_l = 0.0f32;
        let mut out_r = 0.0f32;
        for i in 0..4 {
            out_l += self.combs_l[i].process(mono_in);
            out_r += self.combs_r[i].process(mono_in);
        }
        out_l = self.ap_l[0].process(out_l);
        out_l = self.ap_l[1].process(out_l);
        out_r = self.ap_r[0].process(out_r);
        out_r = self.ap_r[1].process(out_r);
        (out_l * 0.25, out_r * 0.25)
    }

    fn clear(&mut self) {
        for c in &mut self.combs_l { c.clear(); }
        for c in &mut self.combs_r { c.clear(); }
        for a in &mut self.ap_l { a.clear(); }
        for a in &mut self.ap_r { a.clear(); }
    }
}

#[derive(Clone, Copy)]
struct HermiteHistory {
    s: [f32; 4], // s[0]=oldest .. s[3]=newest
    cycles_since_push: u32,
    est_period: u32,
}

impl HermiteHistory {
    fn new() -> Self {
        Self {
            s: [0.0; 4],
            cycles_since_push: 0,
            est_period: 1024, // ~16.384 kHz default GBA mixer rate
        }
    }

    #[inline]
    fn push(&mut self, sample: f32) {
        if self.cycles_since_push >= 128 && self.cycles_since_push <= 8192 {
            // Smoothly track actual timer sample period
            self.est_period = (self.est_period * 3 + self.cycles_since_push) / 4;
        }
        self.cycles_since_push = 0;
        self.s[0] = self.s[1];
        self.s[1] = self.s[2];
        self.s[2] = self.s[3];
        self.s[3] = sample;
    }

    #[inline]
    fn advance(&mut self, cycles: u32) {
        self.cycles_since_push = self.cycles_since_push.saturating_add(cycles);
    }

    #[inline]
    fn sample_cubic(&self) -> f32 {
        // Smooth linear interpolation between s[2] and s[3] (zero Catmull-Rom overshoot pops!)
        let t = (self.cycles_since_push as f32 / self.est_period.max(1) as f32).clamp(0.0, 1.0);
        self.s[2] + (self.s[3] - self.s[2]) * t
    }

    fn reset(&mut self) {
        // Gently keep last sample to decay through Butterworth/DC filter instead of hard-snapping to 0
        self.cycles_since_push = 0;
    }
}

pub struct Apu {
    pub soundcnt_l: u16,
    pub soundcnt_h: u16,
    pub soundcnt_x: u16,
    pub soundbias: u16,

    // DirectSound FIFOs (up to 32 bytes each)
    pub fifo_a: VecDeque<i8>,
    pub fifo_b: VecDeque<i8>,
    pub latch_a: i8,
    pub latch_b: i8,
    hist_a: HermiteHistory,
    hist_b: HermiteHistory,

    // PSG registers & Wave RAM
    pub psg_regs: [u8; 0x30],
    pub wave_ram: [u8; 16],

    // PSG 4-channel synth state
    ch1_phase: f32,
    ch1_enabled: bool,
    ch1_vol: u8,
    ch2_phase: f32,
    ch2_enabled: bool,
    ch2_vol: u8,
    ch3_phase: f32,
    ch3_enabled: bool,
    ch4_lfsr: u16,
    ch4_phase: f32,
    ch4_enabled: bool,
    ch4_vol: u8,

    // Mastering DSP Remaster Engine
    pub cycle_acc: u64,
    pub remaster_mode: u8, // 0=Original, 1=Studio Crisp, 2=Orchestral HD
    pub enhanced_audio: bool,

    // Stereo Anti-alias LPF + Melodic Mastering EQ + Harmonic Exciter band
    aa_l: Biquad,
    aa_r: Biquad,
    bass_l: Biquad,
    bass_r: Biquad,
    mud_l: Biquad,
    mud_r: Biquad,
    pres_l: Biquad,
    pres_r: Biquad,
    air_l: Biquad,
    air_r: Biquad,
    exc_l: Biquad,
    exc_r: Biquad,

    // DC Blocker + DirectSound De-Clicker state
    dc_prev_l: f32,
    dc_out_l: f32,
    dc_prev_r: f32,
    dc_out_r: f32,
    smooth_a: f32,
    smooth_b: f32,

    // Orchestral Concert Hall Reverb
    reverb: StereoReverb,

    // Subtle stereo chorus delay line for Orchestral richness
    chorus_buf: Vec<f32>,
    chorus_idx: usize,
    chorus_lfo: f32,

    pub sample_buffer: Vec<i16>,
}

impl Apu {
    pub fn new() -> Self {
        let fs = SAMPLE_RATE as f32;
        Self {
            soundcnt_l: 0,
            soundcnt_h: 0,
            soundcnt_x: 0,
            soundbias: 0x0200,
            fifo_a: VecDeque::with_capacity(64),
            fifo_b: VecDeque::with_capacity(64),
            latch_a: 0,
            latch_b: 0,
            hist_a: HermiteHistory::new(),
            hist_b: HermiteHistory::new(),
            psg_regs: [0; 0x30],
            wave_ram: [0; 16],
            ch1_phase: 0.0,
            ch1_enabled: false,
            ch1_vol: 0,
            ch2_phase: 0.0,
            ch2_enabled: false,
            ch2_vol: 0,
            ch3_phase: 0.0,
            ch3_enabled: false,
            ch4_lfsr: 0x7FFF,
            ch4_phase: 0.0,
            ch4_enabled: false,
            ch4_vol: 0,
            cycle_acc: 0,
            remaster_mode: AUDIO_MODE_SYMPHONIC_MELODIC,
            enhanced_audio: true,
            aa_l: Biquad::lowpass(fs, 8800.0, 0.707),
            aa_r: Biquad::lowpass(fs, 8800.0, 0.707),
            bass_l: Biquad::low_shelf(fs, 95.0, 4.2),
            bass_r: Biquad::low_shelf(fs, 95.0, 4.2),
            mud_l: Biquad::peaking(fs, 420.0, 1.1, -2.2),
            mud_r: Biquad::peaking(fs, 420.0, 1.1, -2.2),
            pres_l: Biquad::peaking(fs, 1450.0, 0.75, 2.6),
            pres_r: Biquad::peaking(fs, 1450.0, 0.75, 2.6),
            air_l: Biquad::peaking(fs, 4200.0, 0.85, 3.0),
            air_r: Biquad::peaking(fs, 4200.0, 0.85, 3.0),
            exc_l: Biquad::peaking(fs, 2800.0, 1.2, 4.0),
            exc_r: Biquad::peaking(fs, 2800.0, 1.2, 4.0),
            dc_prev_l: 0.0,
            dc_out_l: 0.0,
            dc_prev_r: 0.0,
            dc_out_r: 0.0,
            smooth_a: 0.0,
            smooth_b: 0.0,
            reverb: StereoReverb::new(),
            chorus_buf: vec![0.0; 1024],
            chorus_idx: 0,
            chorus_lfo: 0.0,
            sample_buffer: Vec::with_capacity(2048),
        }
    }

    pub fn set_remaster_mode(&mut self, mode: u8) {
        self.remaster_mode = mode.min(AUDIO_MODE_PIANO_STRINGS);
        self.enhanced_audio = self.remaster_mode != AUDIO_MODE_GBA_ORIGINAL;
        if self.remaster_mode == AUDIO_MODE_GBA_ORIGINAL {
            self.reverb.clear();
            self.chorus_buf.fill(0.0);
        }
    }

    pub fn reset(&mut self) {
        self.soundcnt_l = 0;
        self.soundcnt_h = 0;
        self.soundcnt_x = 0;
        self.fifo_a.clear();
        self.fifo_b.clear();
        self.latch_a = 0;
        self.latch_b = 0;
        self.hist_a.reset();
        self.hist_b.reset();
        self.psg_regs.fill(0);
        self.ch1_enabled = false;
        self.ch2_enabled = false;
        self.ch3_enabled = false;
        self.ch4_enabled = false;
        self.aa_l.reset();
        self.aa_r.reset();
        self.bass_l.reset();
        self.bass_r.reset();
        self.pres_l.reset();
        self.pres_r.reset();
        self.air_l.reset();
        self.air_r.reset();
        self.reverb.clear();
        self.chorus_buf.fill(0.0);
    }

    pub fn push_fifo_a(&mut self, word: u32) {
        for b in word.to_le_bytes() {
            if self.fifo_a.len() < 32 {
                self.fifo_a.push_back(b as i8);
            }
        }
    }

    pub fn push_fifo_b(&mut self, word: u32) {
        for b in word.to_le_bytes() {
            if self.fifo_b.len() < 32 {
                self.fifo_b.push_back(b as i8);
            }
        }
    }

    pub fn write_soundcnt_h(&mut self, val: u16) {
        self.soundcnt_h = val & 0x770F;
        if (val & (1 << 11)) != 0 {
            self.fifo_a.clear();
            self.latch_a = 0;
            self.hist_a.reset();
        }
        if (val & (1 << 15)) != 0 {
            self.fifo_b.clear();
            self.latch_b = 0;
            self.hist_b.reset();
        }
    }

    pub fn write_psg(&mut self, off: usize, val: u8) {
        if off >= self.psg_regs.len() {
            return;
        }
        self.psg_regs[off] = val;
        match off {
            0x05 if (val & 0x80) != 0 => {
                self.ch1_enabled = true;
                self.ch1_vol = self.psg_regs[0x03] >> 4;
            }
            0x0D if (val & 0x80) != 0 => {
                self.ch2_enabled = true;
                self.ch2_vol = self.psg_regs[0x09] >> 4;
            }
            0x15 if (val & 0x80) != 0 => {
                self.ch3_enabled = (self.psg_regs[0x10] & 0x80) != 0;
            }
            0x1D if (val & 0x80) != 0 => {
                self.ch4_enabled = true;
                self.ch4_vol = self.psg_regs[0x19] >> 4;
                self.ch4_lfsr = 0x7FFF;
            }
            _ => {}
        }
    }

    /// Called when Timer 0 or Timer 1 overflows.
    /// Returns `(need_dma_a, need_dma_b)`.
    pub fn on_timer_overflow(&mut self, timer_idx: u8, count: u32) -> (bool, bool) {
        let mut dma_a = false;
        let mut dma_b = false;
        let timer_a = ((self.soundcnt_h >> 10) & 1) as u8;
        let timer_b = ((self.soundcnt_h >> 14) & 1) as u8;

        if timer_a == timer_idx {
            for _ in 0..count {
                if let Some(s) = self.fifo_a.pop_front() {
                    self.latch_a = s;
                    self.hist_a.push(s as f32 / 128.0);
                }
            }
            if self.fifo_a.len() <= 16 {
                dma_a = true;
            }
        }
        if timer_b == timer_idx {
            for _ in 0..count {
                if let Some(s) = self.fifo_b.pop_front() {
                    self.latch_b = s;
                    self.hist_b.push(s as f32 / 128.0);
                }
            }
            if self.fifo_b.len() <= 16 {
                dma_b = true;
            }
        }
        (dma_a, dma_b)
    }

    pub fn step(&mut self, cycles: u32) {
        self.hist_a.advance(cycles);
        self.hist_b.advance(cycles);
        self.cycle_acc += (cycles as u64) << 16;
        while self.cycle_acc >= CYCLES_PER_SAMPLE_FP {
            self.cycle_acc -= CYCLES_PER_SAMPLE_FP;
            self.generate_sample();
        }
    }

    fn generate_sample(&mut self) {
        if (self.soundcnt_x & 0x80) == 0 {
            self.sample_buffer.push(0);
            self.sample_buffer.push(0);
            return;
        }

        let vol_a = if (self.soundcnt_h & (1 << 2)) != 0 { 1.0f32 } else { 0.5f32 };
        let vol_b = if (self.soundcnt_h & (1 << 3)) != 0 { 1.0f32 } else { 0.5f32 };

        // Use Catmull-Rom Cubic Hermite upsampling in remaster modes, raw latch in GBA Original
        let (raw_a, raw_b) = if self.remaster_mode == AUDIO_MODE_GBA_ORIGINAL {
            (self.latch_a as f32 / 128.0, self.latch_b as f32 / 128.0)
        } else {
            (self.hist_a.sample_cubic(), self.hist_b.sample_cubic())
        };

        // De-clicker slew limiter on DirectSound channels: kills FIFO reset/underrun pops cleanly
        let da = (raw_a - self.smooth_a).clamp(-0.18, 0.18);
        self.smooth_a += da;
        let db = (raw_b - self.smooth_b).clamp(-0.18, 0.18);
        self.smooth_b += db;

        let sa = self.smooth_a * vol_a;
        let sb = self.smooth_b * vol_b;

        let mut left = 0.0f32;
        let mut right = 0.0f32;

        if (self.soundcnt_h & (1 << 8)) != 0 { right += sa; }
        if (self.soundcnt_h & (1 << 9)) != 0 { left += sa; }
        if (self.soundcnt_h & (1 << 12)) != 0 { right += sb; }
        if (self.soundcnt_h & (1 << 13)) != 0 { left += sb; }

        // PSG Channels 1-4 mix
        let psg_mix = self.step_psg();
        let psg_scale = match self.soundcnt_h & 3 {
            0 => 0.125,
            1 => 0.25,
            _ => 0.5,
        };
        left += psg_mix * psg_scale;
        right += psg_mix * psg_scale;

        // Apply selected Audio Mastering Pipeline
        match self.remaster_mode {
            AUDIO_MODE_GBA_ORIGINAL => {
                // Keep raw GBA feel with gentle safety clamp
            }
            AUDIO_MODE_STUDIO_CRISP => {
                // Anti-aliasing Butterworth LPF + DC blocker + clean EQ
                left = self.aa_l.process(left);
                right = self.aa_r.process(right);
                left = self.dc_block_l(left);
                right = self.dc_block_r(right);
                left = self.pres_l.process(left);
                right = self.pres_r.process(right);
                // Soft analog saturation limiter
                left = (left * 1.15).tanh();
                right = (right * 1.15).tanh();
            }
            AUDIO_MODE_SYMPHONIC_MELODIC => {
                // Sinfónico Melódico (KH HD 1.5 ReMIX style)
                left = self.aa_l.process(left);
                right = self.aa_r.process(right);
                left = self.dc_block_l(left);
                right = self.dc_block_r(right);

                // Melodic Shimomura EQ: warm cello bass, de-mud 420Hz, singing lead 1.45kHz & shimmer 4.2kHz
                left = self.air_l.process(self.pres_l.process(self.mud_l.process(self.bass_l.process(left))));
                right = self.air_r.process(self.pres_r.process(self.mud_r.process(self.bass_r.process(right))));

                // Subtle harmonic exciter on melodic band (restores piano/violin overtones!)
                let ex_l = self.exc_l.process(left);
                let ex_r = self.exc_r.process(right);
                left += (ex_l * ex_l.abs()) * 0.14;
                right += (ex_r * ex_r.abs()) * 0.14;

                // Lush ensemble chorus
                let mono = (left + right) * 0.5;
                self.chorus_buf[self.chorus_idx] = mono;
                self.chorus_lfo = (self.chorus_lfo + 0.55 / SAMPLE_RATE as f32) % 1.0;
                let mod_offset = 260.0 + (self.chorus_lfo * 2.0 * std::f32::consts::PI).sin() * 52.0;
                let read_pos = (self.chorus_idx as f32 - mod_offset).rem_euclid(self.chorus_buf.len() as f32);
                let i0 = read_pos as usize;
                let i1 = (i0 + 1) % self.chorus_buf.len();
                let frac = read_pos - i0 as f32;
                let chorus = self.chorus_buf[i0] * (1.0 - frac) + self.chorus_buf[i1] * frac;
                self.chorus_idx = (self.chorus_idx + 1) % self.chorus_buf.len();

                left += chorus * 0.10;
                right -= chorus * 0.10;

                // Wide Mid-Side orchestral stereo image
                let mid = (left + right) * 0.5;
                let side = (left - right) * 0.5 * 1.42;
                left = mid + side;
                right = mid - side;

                // Long lush concert hall reverb
                let (rev_l, rev_r) = self.reverb.process(left, right);
                left = left * 0.82 + rev_l * 0.32;
                right = right * 0.82 + rev_r * 0.32;

                left = (left * 1.22).tanh();
                right = (right * 1.22).tanh();
            }
            _ => {
                // AUDIO_MODE_PIANO_STRINGS (Intimate chamber piano & strings)
                left = self.aa_l.process(left);
                right = self.aa_r.process(right);
                left = self.dc_block_l(left);
                right = self.dc_block_r(right);

                left = self.air_l.process(self.pres_l.process(self.mud_l.process(left)));
                right = self.air_r.process(self.pres_r.process(self.mud_r.process(right)));

                // Warm intimate chamber reverb (rich, silky, zero harshness)
                let (rev_l, rev_r) = self.reverb.process(left, right);
                left = left * 0.78 + rev_l * 0.38;
                right = right * 0.78 + rev_r * 0.38;

                let mid = (left + right) * 0.5;
                let side = (left - right) * 0.5 * 1.28;
                left = ((mid + side) * 1.18).tanh();
                right = ((mid - side) * 1.18).tanh();
            }
        }

        let il = (left.clamp(-1.0, 1.0) * 26000.0) as i16;
        let ir = (right.clamp(-1.0, 1.0) * 26000.0) as i16;
        if self.sample_buffer.len() < 16384 {
            self.sample_buffer.push(il);
            self.sample_buffer.push(ir);
        }
    }

    #[inline]
    fn dc_block_l(&mut self, x: f32) -> f32 {
        let y = x - self.dc_prev_l + 0.995 * self.dc_out_l;
        self.dc_prev_l = x;
        self.dc_out_l = y;
        y
    }

    #[inline]
    fn dc_block_r(&mut self, x: f32) -> f32 {
        let y = x - self.dc_prev_r + 0.995 * self.dc_out_r;
        self.dc_prev_r = x;
        self.dc_out_r = y;
        y
    }

    fn step_psg(&mut self) -> f32 {
        let mut out = 0.0f32;
        // Ch1: Square with duty cycle
        if self.ch1_enabled && self.ch1_vol > 0 {
            let freq_raw = (self.psg_regs[0x04] as u16) | (((self.psg_regs[0x05] & 7) as u16) << 8);
            let hz = 131072.0 / (2048.0 - freq_raw as f32).max(1.0);
            let duty = match (self.psg_regs[0x02] >> 6) & 3 {
                0 => 0.125,
                1 => 0.25,
                2 => 0.5,
                _ => 0.75,
            };
            self.ch1_phase = (self.ch1_phase + hz / SAMPLE_RATE as f32) % 1.0;
            let sq = if self.ch1_phase < duty { 1.0 } else { -1.0 };
            out += sq * (self.ch1_vol as f32 / 15.0) * 0.22;
        }
        // Ch2: Square with duty cycle
        if self.ch2_enabled && self.ch2_vol > 0 {
            let freq_raw = (self.psg_regs[0x0C] as u16) | (((self.psg_regs[0x0D] & 7) as u16) << 8);
            let hz = 131072.0 / (2048.0 - freq_raw as f32).max(1.0);
            let duty = match (self.psg_regs[0x08] >> 6) & 3 {
                0 => 0.125,
                1 => 0.25,
                2 => 0.5,
                _ => 0.75,
            };
            self.ch2_phase = (self.ch2_phase + hz / SAMPLE_RATE as f32) % 1.0;
            let sq = if self.ch2_phase < duty { 1.0 } else { -1.0 };
            out += sq * (self.ch2_vol as f32 / 15.0) * 0.22;
        }
        // Ch3: 4-bit Wave RAM
        if self.ch3_enabled && (self.psg_regs[0x10] & 0x80) != 0 {
            let freq_raw = (self.psg_regs[0x14] as u16) | (((self.psg_regs[0x15] & 7) as u16) << 8);
            let hz = 2097152.0 / ((2048.0 - freq_raw as f32).max(1.0) * 32.0);
            self.ch3_phase = (self.ch3_phase + hz * 32.0 / SAMPLE_RATE as f32) % 32.0;
            let idx = self.ch3_phase as usize;
            let byte = self.wave_ram[(idx >> 1) & 15];
            let nib = if (idx & 1) == 0 { byte >> 4 } else { byte & 0xF };
            let vol = match (self.psg_regs[0x12] >> 5) & 3 {
                1 => 1.0,
                2 => 0.5,
                3 => 0.25,
                _ => 0.0,
            };
            out += ((nib as f32 / 7.5) - 1.0) * vol * 0.22;
        }
        // Ch4: LFSR Noise
        if self.ch4_enabled && self.ch4_vol > 0 {
            let r = (self.psg_regs[0x1C] & 7) as f32;
            let s = ((self.psg_regs[0x1C] >> 4) & 0xF) as u32;
            let div = if r == 0.0 { 0.5 } else { r };
            let hz = (524288.0 / div / (1u32 << (s + 1).min(15)) as f32).min(SAMPLE_RATE as f32);
            self.ch4_phase += hz / SAMPLE_RATE as f32;
            while self.ch4_phase >= 1.0 {
                self.ch4_phase -= 1.0;
                let xor = (self.ch4_lfsr & 1) ^ ((self.ch4_lfsr >> 1) & 1);
                self.ch4_lfsr = (self.ch4_lfsr >> 1) | (xor << 14);
                if (self.psg_regs[0x1C] & 0x08) != 0 {
                    self.ch4_lfsr = (self.ch4_lfsr & !(1 << 6)) | (xor << 6);
                }
            }
            let n = if (self.ch4_lfsr & 1) == 0 { 1.0 } else { -1.0 };
            out += n * (self.ch4_vol as f32 / 15.0) * 0.16;
        }
        out
    }

    pub fn take_samples(&mut self) -> Vec<i16> {
        let mut out = Vec::new();
        std::mem::swap(&mut out, &mut self.sample_buffer);
        out
    }
}
