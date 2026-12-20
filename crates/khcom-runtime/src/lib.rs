// Kingdom Hearts: Chain of Memories (B8CP) - Static Recompilation Runtime
// Hybrid AOT Native Rust + ARM7TDMI Fallback + Full GBA Hardware Runtime

pub mod apu;
pub mod arm;
pub mod bios;
pub mod cheats;
pub mod cpu;
pub mod dma;
pub mod generated;
pub mod mem;
pub mod ppu;
pub mod savestate;
pub mod thumb;
pub mod timer;
pub mod voice;

use apu::Apu;
use cheats::CheatEngine;
use cpu::{Cpu, FLAG_I};
use dma::DmaController;
use mem::{Memory, IRQ_DMA0, IRQ_DMA1, IRQ_DMA2, IRQ_DMA3, IRQ_HBLANK, IRQ_VBLANK, IRQ_VCOUNT};
use ppu::{Ppu, GBA_HEIGHT, GBA_WIDTH};
use timer::Timers;
use voice::VoiceTracker;

pub const CYCLES_HDRAW: u32 = 960;
pub const CYCLES_HBLANK: u32 = 272;
pub const CYCLES_SCANLINE: u32 = 1232;
pub const TOTAL_SCANLINES: u16 = 228;

// GBA Key bits (active-high for API; inverted to active-low in KEYINPUT)
pub const KEY_A: u16 = 1 << 0;
pub const KEY_B: u16 = 1 << 1;
pub const KEY_SELECT: u16 = 1 << 2;
pub const KEY_START: u16 = 1 << 3;
pub const KEY_RIGHT: u16 = 1 << 4;
pub const KEY_LEFT: u16 = 1 << 5;
pub const KEY_UP: u16 = 1 << 6;
pub const KEY_DOWN: u16 = 1 << 7;
pub const KEY_R: u16 = 1 << 8;
pub const KEY_L: u16 = 1 << 9;

pub struct Gba {
    pub cpu: Cpu,
    pub mem: Memory,
    pub ppu: Ppu,
    pub apu: Apu,
    pub dma: DmaController,
    pub timers: Timers,
    pub cheats: CheatEngine,
    pub voice: VoiceTracker,
    pub cycle_debt: i32,
    pub frame_count: u64,
    pub aot_enabled: bool,
}

impl Gba {
    pub fn new(rom: Vec<u8>) -> Self {
        Self {
            cpu: Cpu::new(),
            mem: Memory::new(rom),
            ppu: Ppu::new(),
            apu: Apu::new(),
            dma: DmaController::new(),
            timers: Timers::new(),
            cheats: CheatEngine::new(),
            voice: VoiceTracker::new(),
            cycle_debt: 0,
            frame_count: 0,
            aot_enabled: true,
        }
    }

    pub fn set_keys(&mut self, pressed_mask: u16) {
        self.mem.keyinput = (!pressed_mask) & 0x03FF;
    }

    pub fn set_widescreen(&mut self, enabled: bool) {
        self.ppu.widescreen = enabled;
    }

    pub fn set_screen_aspect(&mut self, aspect: f32) {
        self.ppu.set_screen_aspect(aspect);
    }

    pub fn set_color_mode(&mut self, mode: u8) {
        self.ppu.set_color_mode(mode);
    }

    pub fn set_cheat_flags(&mut self, flags: u32) {
        self.cheats.set_flags(flags);
    }

    pub fn add_raw_cheat(&mut self, line: &str) -> bool {
        self.cheats.add_raw_code(line)
    }

    pub fn clear_raw_cheats(&mut self) {
        self.cheats.clear_raw_codes();
    }

    pub fn set_enhanced_audio(&mut self, enabled: bool) {
        self.apu.set_remaster_mode(if enabled {
            apu::AUDIO_MODE_SYMPHONIC_MELODIC
        } else {
            apu::AUDIO_MODE_GBA_ORIGINAL
        });
    }

    pub fn set_audio_mode(&mut self, mode: u8) {
        self.apu.set_remaster_mode(mode);
    }

    pub fn framebuffer(&self) -> (&[u32], usize, usize) {
        let w = self.ppu.last_frame_width;
        if w > GBA_WIDTH {
            (&self.ppu.fb_wide[..w * GBA_HEIGHT], w, GBA_HEIGHT)
        } else {
            (&self.ppu.fb_std, GBA_WIDTH, GBA_HEIGHT)
        }
    }

    pub fn recompiled_function_count() -> usize {
        generated::RECOMPILED_FUNC_COUNT
    }

    /// Run one full GBA frame (228 scanlines = 280,896 cycles @ 59.73 Hz).
    pub fn run_frame(&mut self) {
        for line in 0..TOTAL_SCANLINES {
            self.ppu.vcount = line;

            // VCount match check
            let lyc = self.ppu.dispstat >> 8;
            if line == lyc {
                self.ppu.dispstat |= 1 << 2;
                if (self.ppu.dispstat & (1 << 5)) != 0 {
                    self.mem.request_irq(IRQ_VCOUNT);
                }
            } else {
                self.ppu.dispstat &= !(1 << 2);
            }

            if line == 0 {
                // End of VBlank
                self.ppu.dispstat &= !1;
                self.ppu.reload_affine_refs();
            } else if line == 160 {
                // Start of VBlank
                self.cheats.apply_vblank(&mut self.mem);
                self.ppu.dispstat |= 1;
                if (self.ppu.dispstat & (1 << 3)) != 0 {
                    self.mem.request_irq(IRQ_VBLANK);
                }
                self.trigger_dma_timing(1); // VBlank DMA
            }

            // HDraw (960 cycles)
            self.ppu.dispstat &= !(1 << 1);
            self.step_cycles(CYCLES_HDRAW);

            // Render visible scanline at end of HDraw
            if line < 160 {
                self.ppu.render_scanline(&self.mem.pram, &self.mem.vram, &self.mem.oam);
            }

            // HBlank (272 cycles)
            self.ppu.dispstat |= 1 << 1;
            if (self.ppu.dispstat & (1 << 4)) != 0 {
                self.mem.request_irq(IRQ_HBLANK);
            }
            if line < 160 {
                self.trigger_dma_timing(2); // HBlank DMA
            }
            self.step_cycles(CYCLES_HBLANK);
        }
        let pressed = (!self.mem.keyinput) & 0x03FF;
        self.voice.on_frame(&self.mem, pressed, self.ppu.dispcnt);
        self.frame_count += 1;
    }

    fn step_cycles(&mut self, slice_cycles: u32) {
        self.cycle_debt += slice_cycles as i32;
        while self.cycle_debt > 0 {
            if self.mem.irq_pending() && (self.cpu.cpsr & FLAG_I) == 0 {
                self.mem.halted = false;
                self.cpu.enter_irq();
            }

            let budget = self.cycle_debt as u32;
            let used = if self.mem.halted {
                budget.min(64)
            } else if self.aot_enabled {
                if let Some(c) = generated::try_exec_aot(self, budget) {
                    c
                } else {
                    self.step_cpu_one()
                }
            } else {
                self.step_cpu_one()
            };

            let step = used.max(1);
            let (t_irqs, t0_ovf, t1_ovf) = self.timers.step(step);
            if t_irqs != 0 {
                self.mem.request_irq(t_irqs);
            }
            if t0_ovf > 0 {
                let (da, db) = self.apu.on_timer_overflow(0, t0_ovf);
                if da { self.trigger_sound_dma(0x0400_00A0); }
                if db { self.trigger_sound_dma(0x0400_00A4); }
            }
            if t1_ovf > 0 {
                let (da, db) = self.apu.on_timer_overflow(1, t1_ovf);
                if da { self.trigger_sound_dma(0x0400_00A0); }
                if db { self.trigger_sound_dma(0x0400_00A4); }
            }
            self.apu.step(step);

            self.cycle_debt -= step as i32;
        }
    }

    #[inline]
    pub fn step_cpu_one(&mut self) -> u32 {
        self.cpu.interp_instructions += 1;
        if self.cpu.is_thumb() {
            let pc = self.cpu.r[15] & !1;
            let instr = self.read16(pc);
            self.cpu.r[15] = pc.wrapping_add(2);
            self.exec_thumb(instr)
        } else {
            let pc = self.cpu.r[15] & !3;
            let instr = self.read32(pc);
            self.cpu.r[15] = pc.wrapping_add(4);
            self.exec_arm(instr)
        }
    }

    // ==================== Memory Bus (with I/O dispatch) ====================

    #[inline]
    pub fn read8(&self, addr: u32) -> u8 {
        if (addr >> 24) == 0x04 {
            let hw = self.read_io16(addr & !1);
            if (addr & 1) == 0 { (hw & 0xFF) as u8 } else { (hw >> 8) as u8 }
        } else {
            self.mem.read8_plain(addr)
        }
    }

    #[inline]
    pub fn read16(&self, addr: u32) -> u16 {
        if (addr >> 24) == 0x04 {
            self.read_io16(addr & !1)
        } else {
            self.mem.read16_plain(addr)
        }
    }

    #[inline]
    pub fn read32(&self, addr: u32) -> u32 {
        if (addr >> 24) == 0x04 {
            let a = addr & !3;
            let lo = self.read_io16(a) as u32;
            let hi = self.read_io16(a + 2) as u32;
            lo | (hi << 16)
        } else {
            self.mem.read32_plain(addr)
        }
    }

    #[inline]
    pub fn read32_rot(&self, addr: u32) -> u32 {
        let v = self.read32(addr);
        let shift = (addr & 3) * 8;
        if shift != 0 { v.rotate_right(shift) } else { v }
    }

    #[inline]
    pub fn write8(&mut self, addr: u32, val: u8) {
        if (addr >> 24) == 0x04 {
            let off = addr & 0x3FF;
            if off == 0x301 {
                // HALTCNT
                self.mem.halted = true;
                return;
            }
            if off == 0x300 {
                self.mem.postflg = val;
                return;
            }
            if (0x060..0x090).contains(&off) {
                self.apu.write_psg((off - 0x060) as usize, val);
                return;
            }
            if (0x090..0x0A0).contains(&off) {
                self.apu.wave_ram[(off - 0x090) as usize] = val;
                return;
            }
            let aligned = addr & !1;
            let cur = self.read_io16(aligned);
            let next = if (addr & 1) == 0 {
                (cur & 0xFF00) | (val as u16)
            } else {
                (cur & 0x00FF) | ((val as u16) << 8)
            };
            self.write_io16(aligned, next);
        } else {
            self.mem.write8_plain(addr, val);
        }
    }

    #[inline]
    pub fn write16(&mut self, addr: u32, val: u16) {
        if (addr >> 24) == 0x04 {
            self.write_io16(addr & !1, val);
        } else {
            self.mem.write16_plain(addr, val);
        }
    }

    #[inline]
    pub fn write32(&mut self, addr: u32, val: u32) {
        if (addr >> 24) == 0x04 {
            let off = addr & 0x3FC;
            match off {
                0x0A0 => { self.apu.push_fifo_a(val); return; }
                0x0A4 => { self.apu.push_fifo_b(val); return; }
                0x028 => { self.ppu.bgx[0] = Self::sext28(val); self.ppu.bgx_int[0] = self.ppu.bgx[0]; return; }
                0x02C => { self.ppu.bgy[0] = Self::sext28(val); self.ppu.bgy_int[0] = self.ppu.bgy[0]; return; }
                0x038 => { self.ppu.bgx[1] = Self::sext28(val); self.ppu.bgx_int[1] = self.ppu.bgx[1]; return; }
                0x03C => { self.ppu.bgy[1] = Self::sext28(val); self.ppu.bgy_int[1] = self.ppu.bgy[1]; return; }
                0x0B0 => { self.dma.write_sad(0, val); return; }
                0x0B4 => { self.dma.write_dad(0, val); return; }
                0x0BC => { self.dma.write_sad(1, val); return; }
                0x0C0 => { self.dma.write_dad(1, val); return; }
                0x0C8 => { self.dma.write_sad(2, val); return; }
                0x0CC => { self.dma.write_dad(2, val); return; }
                0x0D4 => { self.dma.write_sad(3, val); return; }
                0x0D8 => { self.dma.write_dad(3, val); return; }
                _ => {}
            }
            let a = addr & !3;
            self.write_io16(a, (val & 0xFFFF) as u16);
            self.write_io16(a + 2, (val >> 16) as u16);
        } else {
            self.mem.write32_plain(addr, val);
        }
    }

    #[inline]
    fn sext28(v: u32) -> i32 {
        (((v & 0x0FFF_FFFF) << 4) as i32) >> 4
    }

    fn read_io16(&self, addr: u32) -> u16 {
        let off = addr & 0x3FE;
        match off {
            0x000 => self.ppu.dispcnt,
            0x004 => self.ppu.dispstat,
            0x006 => self.ppu.vcount,
            0x008 => self.ppu.bgcnt[0],
            0x00A => self.ppu.bgcnt[1],
            0x00C => self.ppu.bgcnt[2],
            0x00E => self.ppu.bgcnt[3],
            0x048 => self.ppu.winin,
            0x04A => self.ppu.winout,
            0x050 => self.ppu.bldcnt,
            0x052 => self.ppu.bldalpha,
            0x080 => self.apu.soundcnt_l,
            0x082 => self.apu.soundcnt_h,
            0x084 => self.apu.soundcnt_x,
            0x088 => self.apu.soundbias,
            0x0BA => self.dma.read_cnt_h(0),
            0x0C6 => self.dma.read_cnt_h(1),
            0x0D2 => self.dma.read_cnt_h(2),
            0x0DE => self.dma.read_cnt_h(3),
            0x100 => self.timers.read_counter(0),
            0x102 => self.timers.read_ctrl(0),
            0x104 => self.timers.read_counter(1),
            0x106 => self.timers.read_ctrl(1),
            0x108 => self.timers.read_counter(2),
            0x10A => self.timers.read_ctrl(2),
            0x10C => self.timers.read_counter(3),
            0x10E => self.timers.read_ctrl(3),
            0x128 => self.mem.siocnt,
            0x130 => self.mem.keyinput,
            0x132 => self.mem.keycnt,
            0x134 => self.mem.rcnt,
            0x200 => self.mem.ie,
            0x202 => self.mem.if_,
            0x204 => self.mem.waitcnt,
            0x208 => self.mem.ime,
            0x300 => self.mem.postflg as u16,
            _ => 0,
        }
    }

    fn write_io16(&mut self, addr: u32, val: u16) {
        let off = addr & 0x3FE;
        match off {
            0x000 => self.ppu.dispcnt = val,
            0x004 => self.ppu.dispstat = (self.ppu.dispstat & 0x0007) | (val & 0xFFF8),
            0x008 => self.ppu.bgcnt[0] = val,
            0x00A => self.ppu.bgcnt[1] = val,
            0x00C => self.ppu.bgcnt[2] = val,
            0x00E => self.ppu.bgcnt[3] = val,
            0x010 => self.ppu.bghofs[0] = val & 0x1FF,
            0x012 => self.ppu.bgvofs[0] = val & 0x1FF,
            0x014 => self.ppu.bghofs[1] = val & 0x1FF,
            0x016 => self.ppu.bgvofs[1] = val & 0x1FF,
            0x018 => self.ppu.bghofs[2] = val & 0x1FF,
            0x01A => self.ppu.bgvofs[2] = val & 0x1FF,
            0x01C => self.ppu.bghofs[3] = val & 0x1FF,
            0x01E => self.ppu.bgvofs[3] = val & 0x1FF,
            0x020 => self.ppu.bgpa[0] = val as i16,
            0x022 => self.ppu.bgpb[0] = val as i16,
            0x024 => self.ppu.bgpc[0] = val as i16,
            0x026 => self.ppu.bgpd[0] = val as i16,
            0x028 => {
                let raw = ((self.ppu.bgx[0] as u32) & 0xFFFF_0000) | (val as u32);
                self.ppu.bgx[0] = Self::sext28(raw);
                self.ppu.bgx_int[0] = self.ppu.bgx[0];
            }
            0x02A => {
                let raw = ((self.ppu.bgx[0] as u32) & 0x0000_FFFF) | ((val as u32) << 16);
                self.ppu.bgx[0] = Self::sext28(raw);
                self.ppu.bgx_int[0] = self.ppu.bgx[0];
            }
            0x02C => {
                let raw = ((self.ppu.bgy[0] as u32) & 0xFFFF_0000) | (val as u32);
                self.ppu.bgy[0] = Self::sext28(raw);
                self.ppu.bgy_int[0] = self.ppu.bgy[0];
            }
            0x02E => {
                let raw = ((self.ppu.bgy[0] as u32) & 0x0000_FFFF) | ((val as u32) << 16);
                self.ppu.bgy[0] = Self::sext28(raw);
                self.ppu.bgy_int[0] = self.ppu.bgy[0];
            }
            0x030 => self.ppu.bgpa[1] = val as i16,
            0x032 => self.ppu.bgpb[1] = val as i16,
            0x034 => self.ppu.bgpc[1] = val as i16,
            0x036 => self.ppu.bgpd[1] = val as i16,
            0x038 => {
                let raw = ((self.ppu.bgx[1] as u32) & 0xFFFF_0000) | (val as u32);
                self.ppu.bgx[1] = Self::sext28(raw);
                self.ppu.bgx_int[1] = self.ppu.bgx[1];
            }
            0x03A => {
                let raw = ((self.ppu.bgx[1] as u32) & 0x0000_FFFF) | ((val as u32) << 16);
                self.ppu.bgx[1] = Self::sext28(raw);
                self.ppu.bgx_int[1] = self.ppu.bgx[1];
            }
            0x03C => {
                let raw = ((self.ppu.bgy[1] as u32) & 0xFFFF_0000) | (val as u32);
                self.ppu.bgy[1] = Self::sext28(raw);
                self.ppu.bgy_int[1] = self.ppu.bgy[1];
            }
            0x03E => {
                let raw = ((self.ppu.bgy[1] as u32) & 0x0000_FFFF) | ((val as u32) << 16);
                self.ppu.bgy[1] = Self::sext28(raw);
                self.ppu.bgy_int[1] = self.ppu.bgy[1];
            }
            0x040 => self.ppu.win0h = val,
            0x042 => self.ppu.win1h = val,
            0x044 => self.ppu.win0v = val,
            0x046 => self.ppu.win1v = val,
            0x048 => self.ppu.winin = val,
            0x04A => self.ppu.winout = val,
            0x04C => self.ppu.mosaic = val,
            0x050 => self.ppu.bldcnt = val,
            0x052 => self.ppu.bldalpha = val,
            0x054 => self.ppu.bldy = val,
            0x060..=0x07E => {
                let idx = (off - 0x060) as usize;
                self.apu.write_psg(idx, (val & 0xFF) as u8);
                self.apu.write_psg(idx + 1, (val >> 8) as u8);
            }
            0x080 => self.apu.soundcnt_l = val,
            0x082 => self.apu.write_soundcnt_h(val),
            0x084 => {
                self.apu.soundcnt_x = (self.apu.soundcnt_x & 0x000F) | (val & 0x0080);
                if (val & 0x80) == 0 {
                    self.apu.reset();
                }
            }
            0x088 => self.apu.soundbias = val,
            0x0B0 => self.dma.ch[0].sad = (self.dma.ch[0].sad & 0xFFFF_0000) | val as u32,
            0x0B2 => self.dma.ch[0].sad = (self.dma.ch[0].sad & 0x0000_FFFF) | ((val as u32) << 16),
            0x0B4 => self.dma.ch[0].dad = (self.dma.ch[0].dad & 0xFFFF_0000) | val as u32,
            0x0B6 => self.dma.ch[0].dad = (self.dma.ch[0].dad & 0x0000_FFFF) | ((val as u32) << 16),
            0x0B8 => self.dma.write_cnt_l(0, val),
            0x0BA => { if self.dma.write_cnt_h(0, val) { self.run_dma_channel(0, false); } }
            0x0BC => self.dma.ch[1].sad = (self.dma.ch[1].sad & 0xFFFF_0000) | val as u32,
            0x0BE => self.dma.ch[1].sad = (self.dma.ch[1].sad & 0x0000_FFFF) | ((val as u32) << 16),
            0x0C0 => self.dma.ch[1].dad = (self.dma.ch[1].dad & 0xFFFF_0000) | val as u32,
            0x0C2 => self.dma.ch[1].dad = (self.dma.ch[1].dad & 0x0000_FFFF) | ((val as u32) << 16),
            0x0C4 => self.dma.write_cnt_l(1, val),
            0x0C6 => { if self.dma.write_cnt_h(1, val) { self.run_dma_channel(1, false); } }
            0x0C8 => self.dma.ch[2].sad = (self.dma.ch[2].sad & 0xFFFF_0000) | val as u32,
            0x0CA => self.dma.ch[2].sad = (self.dma.ch[2].sad & 0x0000_FFFF) | ((val as u32) << 16),
            0x0CC => self.dma.ch[2].dad = (self.dma.ch[2].dad & 0xFFFF_0000) | val as u32,
            0x0CE => self.dma.ch[2].dad = (self.dma.ch[2].dad & 0x0000_FFFF) | ((val as u32) << 16),
            0x0D0 => self.dma.write_cnt_l(2, val),
            0x0D2 => { if self.dma.write_cnt_h(2, val) { self.run_dma_channel(2, false); } }
            0x0D4 => self.dma.ch[3].sad = (self.dma.ch[3].sad & 0xFFFF_0000) | val as u32,
            0x0D6 => self.dma.ch[3].sad = (self.dma.ch[3].sad & 0x0000_FFFF) | ((val as u32) << 16),
            0x0D8 => self.dma.ch[3].dad = (self.dma.ch[3].dad & 0xFFFF_0000) | val as u32,
            0x0DA => self.dma.ch[3].dad = (self.dma.ch[3].dad & 0x0000_FFFF) | ((val as u32) << 16),
            0x0DC => self.dma.write_cnt_l(3, val),
            0x0DE => { if self.dma.write_cnt_h(3, val) { self.run_dma_channel(3, false); } }
            0x100 => self.timers.write_reload(0, val),
            0x102 => self.timers.write_ctrl(0, val),
            0x104 => self.timers.write_reload(1, val),
            0x106 => self.timers.write_ctrl(1, val),
            0x108 => self.timers.write_reload(2, val),
            0x10A => self.timers.write_ctrl(2, val),
            0x10C => self.timers.write_reload(3, val),
            0x10E => self.timers.write_ctrl(3, val),
            0x128 => self.mem.siocnt = val,
            0x132 => self.mem.keycnt = val,
            0x134 => self.mem.rcnt = val,
            0x200 => self.mem.ie = val,
            0x202 => self.mem.if_ &= !val, // Write 1 to acknowledge/clear
            0x204 => self.mem.waitcnt = val,
            0x208 => self.mem.ime = val & 1,
            0x300 => {
                self.mem.postflg = (val & 0xFF) as u8;
                if (val & 0xFF00) != 0 {
                    self.mem.halted = true;
                }
            }
            _ => {}
        }
    }

    // ==================== DMA Execution ====================

    fn trigger_dma_timing(&mut self, timing: u16) {
        for i in 0..4 {
            let cnt_h = self.dma.ch[i].cnt_h;
            if (cnt_h & 0x8000) != 0 && ((cnt_h >> 12) & 3) == timing {
                self.run_dma_channel(i, false);
            }
        }
    }

    fn trigger_sound_dma(&mut self, fifo_addr: u32) {
        for i in 1..=2 {
            let cnt_h = self.dma.ch[i].cnt_h;
            if (cnt_h & 0x8000) != 0 && ((cnt_h >> 12) & 3) == 3 && self.dma.ch[i].dad == fifo_addr {
                self.run_dma_channel(i, true);
            }
        }
    }

    fn run_dma_channel(&mut self, idx: usize, sound_fifo: bool) {
        let cnt_h = self.dma.ch[idx].cnt_h;
        let dst_ctrl = (cnt_h >> 5) & 3;
        let src_ctrl = (cnt_h >> 7) & 3;
        let repeat = (cnt_h & (1 << 9)) != 0;
        let word32 = sound_fifo || (cnt_h & (1 << 10)) != 0;
        let irq = (cnt_h & (1 << 14)) != 0;

        let count = if sound_fifo { 4 } else { self.dma.ch[idx].int_cnt };
        let unit = if word32 { 4u32 } else { 2u32 };

        let mut src = self.dma.ch[idx].int_src;
        let mut dst = self.dma.ch[idx].int_dst;

        for _ in 0..count {
            if word32 {
                let v = self.read32(src);
                self.write32(dst, v);
            } else {
                let v = self.read16(src);
                self.write16(dst, v);
            }
            match src_ctrl {
                0 => src = src.wrapping_add(unit),
                1 => src = src.wrapping_sub(unit),
                _ => {}
            }
            if !sound_fifo {
                match dst_ctrl {
                    0 | 3 => dst = dst.wrapping_add(unit),
                    1 => dst = dst.wrapping_sub(unit),
                    _ => {}
                }
            }
        }

        self.dma.ch[idx].int_src = src;
        if !sound_fifo && dst_ctrl == 3 && repeat {
            self.dma.ch[idx].int_dst = self.dma.ch[idx].dad;
        } else {
            self.dma.ch[idx].int_dst = dst;
        }

        if repeat && ((cnt_h >> 12) & 3) != 0 {
            let raw_cnt = self.dma.ch[idx].cnt_l as u32;
            self.dma.ch[idx].int_cnt = if raw_cnt == 0 {
                if idx == 3 { 0x10000 } else { 0x4000 }
            } else if idx == 3 {
                raw_cnt
            } else {
                raw_cnt & 0x3FFF
            };
        } else {
            self.dma.ch[idx].cnt_h &= !0x8000;
        }

        if irq {
            self.mem.request_irq(match idx {
                0 => IRQ_DMA0,
                1 => IRQ_DMA1,
                2 => IRQ_DMA2,
                _ => IRQ_DMA3,
            });
        }
    }
}
