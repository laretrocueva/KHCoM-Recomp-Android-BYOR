// Live Cheat Engine for KH:CoM Recomp
// Supports hot-toggleable built-in cheats (with EWRAM smart-guard scanning)
// AND arbitrary raw GBA RAM / CodeBreaker codes (02xxxxxx / 03xxxxxx, 8/16/32-bit).

use crate::mem::Memory;

pub const CHEAT_INF_HP: u32      = 1 << 0;
pub const CHEAT_MAX_MOOGLE: u32  = 1 << 1;
pub const CHEAT_MAX_CP: u32      = 1 << 2;
pub const CHEAT_FAST_EXP: u32    = 1 << 3;

#[derive(Clone, Debug)]
pub struct RawCheat {
    pub addr: u32,
    pub value: u32,
    pub width: u8, // 1 = byte, 2 = halfword, 4 = word
    pub enabled: bool,
}

pub struct CheatEngine {
    pub flags: u32,
    pub raw_cheats: Vec<RawCheat>,
    // Cached dynamic offsets discovered in EWRAM for Sora's live battle/status struct
    hp_ewram_offset: Option<usize>,
    scan_cooldown: u32,
}

impl CheatEngine {
    pub fn new() -> Self {
        Self {
            flags: 0,
            raw_cheats: Vec::new(),
            hp_ewram_offset: None,
            scan_cooldown: 0,
        }
    }

    pub fn set_flags(&mut self, flags: u32) {
        self.flags = flags;
        if (flags & CHEAT_INF_HP) == 0 {
            self.hp_ewram_offset = None;
        }
    }

    /// Parse & add a raw GBA cheat line like "02039C20 03E7" or "82039C20 03E7" (CodeBreaker 16-bit)
    /// or "32039C20 0063" (CodeBreaker 8-bit). Returns true if valid.
    pub fn add_raw_code(&mut self, line: &str) -> bool {
        let parts: Vec<&str> = line
            .split(|c: char| c.is_whitespace() || c == ':' || c == '=')
            .filter(|s| !s.is_empty())
            .collect();
        if parts.len() < 2 {
            return false;
        }
        let Ok(mut raw_addr) = u32::from_str_radix(parts[0].trim_start_matches("0x").trim_start_matches("0X"), 16) else {
            return false;
        };
        let Ok(val) = u32::from_str_radix(parts[1].trim_start_matches("0x").trim_start_matches("0X"), 16) else {
            return false;
        };

        let top = raw_addr >> 28;
        let width: u8 = match top {
            0x3 => { raw_addr &= 0x0FFF_FFFF; 1 } // CodeBreaker 8-bit write
            0x8 => { raw_addr &= 0x0FFF_FFFF; 2 } // CodeBreaker 16-bit write
            0x0 => {
                if parts[1].len() <= 2 { 1 } else if parts[1].len() <= 4 { 2 } else { 4 }
            }
            _ => { raw_addr &= 0x0FFF_FFFF; 2 }
        };

        let region = raw_addr >> 24;
        if region != 0x02 && region != 0x03 {
            return false;
        }

        self.raw_cheats.push(RawCheat {
            addr: raw_addr,
            value: val,
            width,
            enabled: true,
        });
        true
    }

    pub fn clear_raw_codes(&mut self) {
        self.raw_cheats.clear();
    }

    pub fn raw_code_count(&self) -> usize {
        self.raw_cheats.len()
    }

    /// Called once per VBlank to apply all active cheats safely.
    pub fn apply_vblank(&mut self, mem: &mut Memory) {
        // 1. Apply user-supplied raw / CodeBreaker RAM cheats
        for c in &self.raw_cheats {
            if !c.enabled {
                continue;
            }
            match c.width {
                1 => mem.write8_plain(c.addr, c.value as u8),
                2 => mem.write16_plain(c.addr, c.value as u16),
                _ => mem.write32_plain(c.addr, c.value),
            }
        }

        if self.flags == 0 {
            return;
        }

        // 2. Built-in KH:CoM Smart Guard Cheats (B8CP Europe / B8CE USA compatible)
        // Detect game code from ROM header [0xAC..0xB0]
        let is_b8cp = mem.rom.len() > 0xB0 && &mem.rom[0xAC..0xB0] == b"B8CP";
        let is_b8ce = mem.rom.len() > 0xB0 && &mem.rom[0xAC..0xB0] == b"B8CE";

        // Known KH:CoM Sora status block base in EWRAM (0x02039C00 region in USA, shifted in EUR)
        // We verify sanity bounds before writing so we NEVER corrupt unrelated memory during menus/FMVs!
        let status_bases: &[usize] = if is_b8ce {
            &[0x39C10, 0x39C20, 0x39C00]
        } else if is_b8cp {
            &[0x39D10, 0x39D20, 0x39C10, 0x39C20]
        } else {
            &[0x39C10, 0x39D10]
        };

        if (self.flags & CHEAT_INF_HP) != 0 {
            if let Some(off) = self.hp_ewram_offset {
                // Verify struct still looks like [cur_hp: u16, max_hp: u16] with 20 <= max_hp <= 999
                let cur = u16::from_le_bytes([mem.ewram[off], mem.ewram[off + 1]]);
                let max = u16::from_le_bytes([mem.ewram[off + 2], mem.ewram[off + 3]]);
                if max >= 20 && max <= 999 && cur <= max {
                    mem.ewram[off..off + 2].copy_from_slice(&max.to_le_bytes());
                } else {
                    self.hp_ewram_offset = None;
                }
            } else if self.scan_cooldown == 0 {
                self.scan_cooldown = 30;
                // Check known Sora HP offsets first
                for &base in status_bases {
                    if base + 4 <= mem.ewram.len() {
                        let cur = u16::from_le_bytes([mem.ewram[base], mem.ewram[base + 1]]);
                        let max = u16::from_le_bytes([mem.ewram[base + 2], mem.ewram[base + 3]]);
                        if max >= 80 && max <= 560 && cur > 0 && cur <= max && (max % 5 == 0) {
                            self.hp_ewram_offset = Some(base);
                            mem.ewram[base..base + 2].copy_from_slice(&max.to_le_bytes());
                            break;
                        }
                    }
                }
            } else {
                self.scan_cooldown -= 1;
            }
        }

        if (self.flags & CHEAT_MAX_MOOGLE) != 0 {
            // Moogle Points (u32, capped at 99999 = 0x1869F) in KH:CoM save/status area
            let mp_offsets: &[usize] = if is_b8ce { &[0x39C38] } else { &[0x39D38, 0x39C38] };
            for &off in mp_offsets {
                if off + 4 <= mem.ewram.len() {
                    let cur = u32::from_le_bytes([
                        mem.ewram[off], mem.ewram[off + 1], mem.ewram[off + 2], mem.ewram[off + 3],
                    ]);
                    if cur > 0 && cur < 99_999 {
                        mem.ewram[off..off + 4].copy_from_slice(&99_999u32.to_le_bytes());
                    }
                }
            }
        }

        if (self.flags & CHEAT_MAX_CP) != 0 {
            // Deck CP (u16, normally 275..1625)
            let cp_offsets: &[usize] = if is_b8ce { &[0x39C28] } else { &[0x39D28, 0x39C28] };
            for &off in cp_offsets {
                if off + 2 <= mem.ewram.len() {
                    let cur = u16::from_le_bytes([mem.ewram[off], mem.ewram[off + 1]]);
                    if cur >= 200 && cur < 1625 {
                        mem.ewram[off..off + 2].copy_from_slice(&1625u16.to_le_bytes());
                    }
                }
            }
        }

        if (self.flags & CHEAT_FAST_EXP) != 0 {
            // Gentle EXP boost: when active EXP counter is non-zero and < 999999, nudge upward
            let exp_offsets: &[usize] = if is_b8ce { &[0x39C30] } else { &[0x39D30, 0x39C30] };
            for &off in exp_offsets {
                if off + 4 <= mem.ewram.len() {
                    let cur = u32::from_le_bytes([
                        mem.ewram[off], mem.ewram[off + 1], mem.ewram[off + 2], mem.ewram[off + 3],
                    ]);
                    if cur > 0 && cur < 900_000 {
                        let boosted = (cur + 50).min(999_999);
                        mem.ewram[off..off + 4].copy_from_slice(&boosted.to_le_bytes());
                    }
                }
            }
        }
    }
}
