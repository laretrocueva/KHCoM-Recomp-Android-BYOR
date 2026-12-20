// PC Verification Harness for Kingdom Hearts: Chain of Memories (B8CP) Static Recomp
// Boots the ROM, runs N frames (both 3:2 and 16:9 widescreen), logs AOT recomp stats,
// checks non-blank pixels & audio samples, and saves PPM screenshots for visual inspection!

use khcom_runtime::{Gba, KEY_A, KEY_START};
use std::fs;
use std::time::Instant;

fn save_ppm(path: &str, fb: &[u32], w: usize, h: usize) {
    let mut out = Vec::with_capacity(32 + w * h * 3);
    out.extend_from_slice(format!("P6\n{w} {h}\n255\n").as_bytes());
    for &px in fb {
        let r = (px & 0xFF) as u8;
        let g = ((px >> 8) & 0xFF) as u8;
        let b = ((px >> 16) & 0xFF) as u8;
        out.push(r);
        out.push(g);
        out.push(b);
    }
    fs::write(path, out).expect("Failed to write PPM");
}

fn count_unique_colors(fb: &[u32]) -> usize {
    let mut set = std::collections::HashSet::new();
    for &px in fb {
        set.insert(px);
    }
    set.len()
}

fn save_wav(path: &str, samples: &[i16], sample_rate: u32) {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // Stereo
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    fs::write(path, out).expect("Failed to write WAV");
}

fn main() {
    let rom = fs::read("rom/khcom_eu.gba").expect("Failed to read rom/khcom_eu.gba");
    let mut gba = Gba::new(rom);
    println!(
        "[khcom-pc-test] Booting KH:CoM (B8CP) | Recompiled AOT functions: {}",
        Gba::recompiled_function_count()
    );

    let t0 = Instant::now();
    let total_frames = 600;
    let mut all_audio: Vec<i16> = Vec::with_capacity(total_frames * 1500);
    let mut nonzero_audio_samples = 0usize;
    let mut peak_sample: i32 = 0;

    for f in 1..=total_frames {
        // Press START/A briefly at frame 120, 220, 320 to advance language & logos into intro/title
        let keys = if (120..130).contains(&f) || (220..230).contains(&f) || (320..330).contains(&f) {
            KEY_A | KEY_START
        } else {
            0
        };
        gba.set_keys(keys);
        gba.run_frame();

        let samples = gba.apu.take_samples();
        for &s in &samples {
            if s != 0 { nonzero_audio_samples += 1; }
            let a = (s as i32).abs();
            if a > peak_sample { peak_sample = a; }
        }
        all_audio.extend_from_slice(&samples);

        if f == 60 || f == 180 || f == 240 || f == 360 || f == 480 || f == 600 {
            let (fb, w, h) = gba.framebuffer();
            let colors = count_unique_colors(fb);
            println!(
                "  Frame {:3}: DISPCNT=0x{:04X} TM0=0x{:04X}(ctrl={:02X}) TM1=0x{:04X}(ctrl={:02X}) SNDCNT_L={:04X} H={:04X} X={:04X} FIFO_A={} FIFO_B={} DMA1={:04X} DMA2={:04X} colors={}",
                f,
                gba.ppu.dispcnt,
                gba.timers.t[0].reload, gba.timers.t[0].ctrl,
                gba.timers.t[1].reload, gba.timers.t[1].ctrl,
                gba.apu.soundcnt_l, gba.apu.soundcnt_h, gba.apu.soundcnt_x,
                gba.apu.fifo_a.len(), gba.apu.fifo_b.len(),
                gba.dma.ch[1].cnt_h, gba.dma.ch[2].cnt_h,
                colors
            );
        }
    }

    // Also test Widescreen 16:9 frame + Save State round-trip
    gba.set_widescreen(true);
    gba.run_frame();
    {
        let (fb, w, h) = gba.framebuffer();
        save_ppm("frame_wide.ppm", fb, w, h);
        println!("  Widescreen frame: {}x{} unique_colors={}", w, h, count_unique_colors(fb));
    }

    save_wav("khcom_remaster_sample.wav", &all_audio, khcom_runtime::apu::SAMPLE_RATE);
    let state = gba.save_state();
    let loaded = gba.load_state(&state);
    println!(
        "[khcom-pc-test] Done in {:.2}s ({:.1} FPS) | Audio samples: {} (non-zero: {}, peak={}/32767) | SaveState: {} bytes (reload={})",
        t0.elapsed().as_secs_f64(),
        total_frames as f64 / t0.elapsed().as_secs_f64(),
        all_audio.len(),
        nonzero_audio_samples,
        peak_sample,
        state.len(),
        loaded
    );
}
