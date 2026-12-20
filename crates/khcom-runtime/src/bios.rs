// GBA BIOS HLE (SWI 0x00 .. 0x2A)
// Implements all SWI calls used by Kingdom Hearts: Chain of Memories (B8CP) and standard GBA titles.

use crate::Gba;

impl Gba {
    pub fn handle_swi(&mut self, comment: u8) {
        match comment {
            0x00 => {
                // SoftReset
                self.cpu.r[13] = 0x0300_7F00;
                self.cpu.sp_irq = 0x0300_7FA0;
                self.cpu.sp_svc = 0x0300_7FE0;
                self.cpu.cpsr = 0x1F;
                for i in 0..13 {
                    self.cpu.r[i] = 0;
                }
                self.cpu.r[14] = 0;
                let flag = self.read8(0x0300_7FFA);
                self.cpu.r[15] = if flag == 0 { 0x0800_0000 } else { 0x0200_0000 };
            }
            0x01 => {
                // RegisterRamReset
                let flags = self.cpu.r[0];
                if (flags & 0x01) != 0 {
                    self.mem.ewram.fill(0);
                }
                if (flags & 0x02) != 0 {
                    let end = self.mem.iwram.len() - 0x200;
                    self.mem.iwram[..end].fill(0);
                }
                if (flags & 0x04) != 0 {
                    self.mem.pram.fill(0);
                }
                if (flags & 0x08) != 0 {
                    self.mem.vram.fill(0);
                }
                if (flags & 0x10) != 0 {
                    self.mem.oam.fill(0);
                }
                if (flags & 0x20) != 0 {
                    self.mem.siocnt = 0;
                    self.mem.rcnt = 0;
                }
                if (flags & 0x40) != 0 {
                    self.apu.reset();
                }
                if (flags & 0x80) != 0 {
                    self.ppu.dispcnt = 0x0080;
                }
            }
            0x02 => {
                // Halt
                self.mem.halted = true;
            }
            0x03 => {
                // Stop
                self.mem.halted = true;
            }
            0x04 => {
                // IntrWait(r0 = discard_old, r1 = flags)
                let discard = self.cpu.r[0] != 0;
                let flags = (self.cpu.r[1] & 0xFFFF) as u16;
                self.swi_intr_wait(discard, flags);
            }
            0x05 => {
                // VBlankIntrWait() -> IntrWait(1, IRQ_VBLANK)
                self.swi_intr_wait(true, 1);
            }
            0x06 => {
                // Div(r0 = num, r1 = den) -> r0 = num/den, r1 = num%den, r3 = |num/den|
                let num = self.cpu.r[0] as i32;
                let den = self.cpu.r[1] as i32;
                if den == 0 {
                    self.cpu.r[0] = if num < 0 { (-1i32) as u32 } else { 1 };
                    self.cpu.r[1] = num as u32;
                    self.cpu.r[3] = 1;
                } else if num == i32::MIN && den == -1 {
                    self.cpu.r[0] = i32::MIN as u32;
                    self.cpu.r[1] = 0;
                    self.cpu.r[3] = i32::MIN as u32;
                } else {
                    let q = num / den;
                    let r = num % den;
                    self.cpu.r[0] = q as u32;
                    self.cpu.r[1] = r as u32;
                    self.cpu.r[3] = q.wrapping_abs() as u32;
                }
            }
            0x07 => {
                // DivArm(r0 = den, r1 = num)
                let den = self.cpu.r[0] as i32;
                let num = self.cpu.r[1] as i32;
                if den == 0 {
                    self.cpu.r[0] = if num < 0 { (-1i32) as u32 } else { 1 };
                    self.cpu.r[1] = num as u32;
                    self.cpu.r[3] = 1;
                } else if num == i32::MIN && den == -1 {
                    self.cpu.r[0] = i32::MIN as u32;
                    self.cpu.r[1] = 0;
                    self.cpu.r[3] = i32::MIN as u32;
                } else {
                    let q = num / den;
                    let r = num % den;
                    self.cpu.r[0] = q as u32;
                    self.cpu.r[1] = r as u32;
                    self.cpu.r[3] = q.wrapping_abs() as u32;
                }
            }
            0x08 => {
                // Sqrt(r0 = val)
                let val = self.cpu.r[0];
                let res = (val as f64).sqrt() as u32;
                self.cpu.r[0] = res;
            }
            0x09 => {
                // ArcTan(r0 = i16 tan)
                let tan = (self.cpu.r[0] as i16) as f64 / 16384.0;
                let rad = tan.atan();
                let res = (rad * (0x8000 as f64 / std::f64::consts::PI)).round() as i32;
                self.cpu.r[0] = (res as i16) as u32;
            }
            0x0A => {
                // ArcTan2(r0 = i16 x, r1 = i16 y) -> u16 angle [0..0xFFFF]
                let x = (self.cpu.r[0] as i16) as f64;
                let y = (self.cpu.r[1] as i16) as f64;
                let res: u16 = if y == 0.0 {
                    if x >= 0.0 { 0 } else { 0x8000 }
                } else {
                    let mut rad = y.atan2(x);
                    if rad < 0.0 {
                        rad += 2.0 * std::f64::consts::PI;
                    }
                    ((rad * (65536.0 / (2.0 * std::f64::consts::PI))).round() as u32 & 0xFFFF) as u16
                };
                self.cpu.r[0] = res as u32;
            }
            0x0B => {
                // CpuSet(r0 = src, r1 = dst, r2 = mode/count)
                let mut src = self.cpu.r[0];
                let mut dst = self.cpu.r[1];
                let mode = self.cpu.r[2];
                let count = mode & 0x1FFFFF;
                let fixed = (mode & (1 << 24)) != 0;
                let word32 = (mode & (1 << 26)) != 0;
                if word32 {
                    src &= !3;
                    dst &= !3;
                    let fill_val = if fixed { self.read32(src) } else { 0 };
                    for _ in 0..count {
                        let v = if fixed { fill_val } else { self.read32(src) };
                        self.write32(dst, v);
                        if !fixed {
                            src = src.wrapping_add(4);
                        }
                        dst = dst.wrapping_add(4);
                    }
                } else {
                    src &= !1;
                    dst &= !1;
                    let fill_val = if fixed { self.read16(src) } else { 0 };
                    for _ in 0..count {
                        let v = if fixed { fill_val } else { self.read16(src) };
                        self.write16(dst, v);
                        if !fixed {
                            src = src.wrapping_add(2);
                        }
                        dst = dst.wrapping_add(2);
                    }
                }
            }
            0x0C => {
                // CpuFastSet(r0 = src, r1 = dst, r2 = mode/count)
                let mut src = self.cpu.r[0] & !3;
                let mut dst = self.cpu.r[1] & !3;
                let mode = self.cpu.r[2];
                let count = (mode & 0x1FFFFF).wrapping_add(7) & !7;
                let fixed = (mode & (1 << 24)) != 0;
                let fill_val = if fixed { self.read32(src) } else { 0 };
                for _ in 0..count {
                    let v = if fixed { fill_val } else { self.read32(src) };
                    self.write32(dst, v);
                    if !fixed {
                        src = src.wrapping_add(4);
                    }
                    dst = dst.wrapping_add(4);
                }
            }
            0x0D => {
                // GetBiosChecksum
                self.cpu.r[0] = 0xBAAE_187F;
            }
            0x0E => {
                // BgAffineSet(r0 = src, r1 = dst, r2 = count)
                let mut src = self.cpu.r[0];
                let mut dst = self.cpu.r[1];
                let count = self.cpu.r[2];
                for _ in 0..count {
                    let orig_x = self.read32(src) as i32;
                    let orig_y = self.read32(src + 4) as i32;
                    let disp_x = self.read16(src + 8) as i16 as i32;
                    let disp_y = self.read16(src + 10) as i16 as i32;
                    let sx = self.read16(src + 12) as i16 as f64 / 256.0;
                    let sy = self.read16(src + 14) as i16 as f64 / 256.0;
                    let alpha = (self.read16(src + 16) >> 8) as f64 * (2.0 * std::f64::consts::PI / 256.0);
                    let sin_a = alpha.sin();
                    let cos_a = alpha.cos();
                    let pa = (cos_a * sx * 256.0).round() as i16;
                    let pb = (-sin_a * sx * 256.0).round() as i16;
                    let pc = (sin_a * sy * 256.0).round() as i16;
                    let pd = (cos_a * sy * 256.0).round() as i16;
                    let start_x = orig_x - (pa as i32) * disp_x - (pb as i32) * disp_y;
                    let start_y = orig_y - (pc as i32) * disp_x - (pd as i32) * disp_y;

                    self.write16(dst, pa as u16);
                    self.write16(dst + 2, pb as u16);
                    self.write16(dst + 4, pc as u16);
                    self.write16(dst + 6, pd as u16);
                    self.write32(dst + 8, start_x as u32);
                    self.write32(dst + 12, start_y as u32);

                    src = src.wrapping_add(20);
                    dst = dst.wrapping_add(16);
                }
            }
            0x0F => {
                // ObjAffineSet(r0 = src, r1 = dst, r2 = count, r3 = offset)
                let mut src = self.cpu.r[0];
                let mut dst = self.cpu.r[1];
                let count = self.cpu.r[2];
                let offset = self.cpu.r[3];
                for _ in 0..count {
                    let sx = self.read16(src) as i16 as f64 / 256.0;
                    let sy = self.read16(src + 2) as i16 as f64 / 256.0;
                    let alpha = (self.read16(src + 4) >> 8) as f64 * (2.0 * std::f64::consts::PI / 256.0);
                    let sin_a = alpha.sin();
                    let cos_a = alpha.cos();
                    let pa = (cos_a * sx * 256.0).round() as i16;
                    let pb = (-sin_a * sx * 256.0).round() as i16;
                    let pc = (sin_a * sy * 256.0).round() as i16;
                    let pd = (cos_a * sy * 256.0).round() as i16;

                    self.write16(dst, pa as u16);
                    dst = dst.wrapping_add(offset);
                    self.write16(dst, pb as u16);
                    dst = dst.wrapping_add(offset);
                    self.write16(dst, pc as u16);
                    dst = dst.wrapping_add(offset);
                    self.write16(dst, pd as u16);
                    dst = dst.wrapping_add(offset);

                    src = src.wrapping_add(8);
                }
            }
            0x10 => {
                // BitUnPack(r0 = src, r1 = dst, r2 = info)
                let mut src = self.cpu.r[0];
                let mut dst = self.cpu.r[1];
                let info = self.cpu.r[2];
                let len = self.read16(info) as u32;
                let src_w = self.read8(info + 2) as u32;
                let dst_w = self.read8(info + 3) as u32;
                let data_off_raw = self.read32(info + 4);
                let data_off = data_off_raw & 0x7FFF_FFFF;
                let zero_flag = (data_off_raw & 0x8000_0000) != 0;
                if src_w == 0 || dst_w == 0 {
                    return;
                }
                let src_mask = (1u32 << src_w) - 1;
                let mut out_word = 0u32;
                let mut out_bits = 0u32;
                for _ in 0..len {
                    let byte = self.read8(src) as u32;
                    src = src.wrapping_add(1);
                    let mut b = 0u32;
                    while b < 8 {
                        let mut unit = (byte >> b) & src_mask;
                        if unit != 0 || zero_flag {
                            unit = unit.wrapping_add(data_off);
                        }
                        out_word |= unit << out_bits;
                        out_bits += dst_w;
                        if out_bits >= 32 {
                            self.write32(dst, out_word);
                            dst = dst.wrapping_add(4);
                            out_word = 0;
                            out_bits = 0;
                        }
                        b += src_w;
                    }
                }
            }
            0x11 => {
                // LZ77UnCompWram (8-bit writes)
                self.swi_lz77(false);
            }
            0x12 => {
                // LZ77UnCompVram (16-bit writes)
                self.swi_lz77(true);
            }
            0x13 => {
                // HuffUnComp
                self.swi_huff();
            }
            0x14 => {
                // RLUnCompWram (8-bit writes)
                self.swi_rl(false);
            }
            0x15 => {
                // RLUnCompVram (16-bit writes)
                self.swi_rl(true);
            }
            0x16 => {
                // Diff8bitUnFilterWram
                self.swi_diff8(false);
            }
            0x17 => {
                // Diff8bitUnFilterVram
                self.swi_diff8(true);
            }
            0x18 => {
                // Diff16bitUnFilter
                self.swi_diff16();
            }
            0x1F => {
                // MidiKey2Freq(r0 = wave_data, r1 = mk, r2 = fp)
                let wave = self.cpu.r[0];
                let mk = self.cpu.r[1] as f64;
                let fp = self.cpu.r[2] as f64;
                let freq = self.read32(wave + 4) as f64;
                let exp = (180.0 - mk - fp / 256.0) / 12.0;
                let res = (freq / 2.0f64.powf(exp)) as u32;
                self.cpu.r[0] = res;
            }
            _ => {
                // Unimplemented/sound BIOS calls: safe no-op
            }
        }
    }

    fn swi_intr_wait(&mut self, discard_old: bool, flags: u16) {
        self.mem.ime = 1;
        let check_addr = 0x0300_7FF8u32;
        let mut cur = self.read16(check_addr);
        if discard_old && !self.cpu.in_intr_wait {
            cur &= !flags;
            self.write16(check_addr, cur);
        }
        if (cur & flags) != 0 {
            self.write16(check_addr, cur & !flags);
            self.cpu.in_intr_wait = false;
            self.mem.halted = false;
        } else {
            self.cpu.in_intr_wait = true;
            // Rewind PC to re-execute SWI after IRQ wakes us up
            let instr_size = if self.cpu.is_thumb() { 2 } else { 4 };
            self.cpu.r[15] = self.cpu.r[15].wrapping_sub(instr_size);
            self.mem.halted = true;
        }
    }

    fn swi_lz77(&mut self, vram_16bit: bool) {
        let mut src = self.cpu.r[0];
        let mut dst = self.cpu.r[1];
        let header = self.read32(src);
        src = src.wrapping_add(4);
        let rem = (header >> 8) as usize;
        if rem == 0 {
            return;
        }
        let mut out_buf: Vec<u8> = Vec::with_capacity(rem.min(0x20000));
        while out_buf.len() < rem {
            let flags = self.read8(src);
            src = src.wrapping_add(1);
            for bit in (0..8).rev() {
                if out_buf.len() >= rem {
                    break;
                }
                if (flags & (1 << bit)) == 0 {
                    let b = self.read8(src);
                    src = src.wrapping_add(1);
                    out_buf.push(b);
                } else {
                    let b1 = self.read8(src) as usize;
                    let b2 = self.read8(src + 1) as usize;
                    src = src.wrapping_add(2);
                    let len = ((b1 >> 4) & 0xF) + 3;
                    let disp = (((b1 & 0xF) << 8) | b2) + 1;
                    for _ in 0..len {
                        if out_buf.len() >= rem {
                            break;
                        }
                        let val = if disp <= out_buf.len() {
                            out_buf[out_buf.len() - disp]
                        } else {
                            0
                        };
                        out_buf.push(val);
                    }
                }
            }
        }
        if vram_16bit {
            let mut i = 0;
            while i + 1 < out_buf.len() {
                let hw = u16::from_le_bytes([out_buf[i], out_buf[i + 1]]);
                self.write16(dst, hw);
                dst = dst.wrapping_add(2);
                i += 2;
            }
            if i < out_buf.len() {
                self.write16(dst, out_buf[i] as u16);
            }
        } else {
            for b in out_buf {
                self.write8(dst, b);
                dst = dst.wrapping_add(1);
            }
        }
        let _ = rem;
    }

    fn swi_huff(&mut self) {
        let mut src = self.cpu.r[0];
        let mut dst = self.cpu.r[1];
        let header = self.read32(src);
        src = src.wrapping_add(4);
        let bit_depth = (header & 0xF) as u32;
        if bit_depth != 4 && bit_depth != 8 {
            return;
        }
        let rem = (header >> 8) as usize;
        let tree_size = ((self.read8(src) as u32) + 1) * 2;
        let tree_base = src;
        let mut data_ptr = src.wrapping_add(tree_size);
        let mut node_addr = tree_base.wrapping_add(1);
        let mut out_word = 0u32;
        let mut out_bits = 0u32;
        let mut written = 0usize;

        while written < rem {
            let bits = self.read32(data_ptr);
            data_ptr = data_ptr.wrapping_add(4);
            for b in (0..32).rev() {
                if written >= rem {
                    break;
                }
                let node = self.read8(node_addr);
                let bit = (bits >> b) & 1;
                let is_leaf = if bit == 0 { (node & 0x80) != 0 } else { (node & 0x40) != 0 };
                let offset = ((node & 0x3F) as u32 + 1) * 2;
                let next_addr = (node_addr & !1).wrapping_add(offset).wrapping_add(bit);
                if is_leaf {
                    let val = self.read8(next_addr) as u32;
                    out_word |= val << out_bits;
                    out_bits += bit_depth;
                    if out_bits == 32 {
                        self.write32(dst, out_word);
                        dst = dst.wrapping_add(4);
                        out_word = 0;
                        out_bits = 0;
                        written += 4;
                    }
                    node_addr = tree_base.wrapping_add(1);
                } else {
                    node_addr = next_addr;
                }
            }
        }
    }

    fn swi_rl(&mut self, vram_16bit: bool) {
        let mut src = self.cpu.r[0];
        let mut dst = self.cpu.r[1];
        let header = self.read32(src);
        src = src.wrapping_add(4);
        let rem = (header >> 8) as usize;
        let mut out_buf = Vec::with_capacity(rem.min(0x20000));
        while out_buf.len() < rem {
            let flag = self.read8(src);
            src = src.wrapping_add(1);
            if (flag & 0x80) != 0 {
                let len = ((flag & 0x7F) as usize) + 3;
                let val = self.read8(src);
                src = src.wrapping_add(1);
                for _ in 0..len {
                    if out_buf.len() < rem {
                        out_buf.push(val);
                    }
                }
            } else {
                let len = ((flag & 0x7F) as usize) + 1;
                for _ in 0..len {
                    let val = self.read8(src);
                    src = src.wrapping_add(1);
                    if out_buf.len() < rem {
                        out_buf.push(val);
                    }
                }
            }
        }
        if vram_16bit {
            let mut i = 0;
            while i + 1 < out_buf.len() {
                self.write16(dst, u16::from_le_bytes([out_buf[i], out_buf[i + 1]]));
                dst = dst.wrapping_add(2);
                i += 2;
            }
        } else {
            for b in out_buf {
                self.write8(dst, b);
                dst = dst.wrapping_add(1);
            }
        }
    }

    fn swi_diff8(&mut self, vram_16bit: bool) {
        let mut src = self.cpu.r[0];
        let mut dst = self.cpu.r[1];
        let header = self.read32(src);
        src = src.wrapping_add(4);
        let rem = (header >> 8) as usize;
        let mut prev = 0u8;
        if vram_16bit {
            let mut i = 0;
            while i + 1 < rem {
                let b0 = prev.wrapping_add(self.read8(src));
                prev = b0;
                src = src.wrapping_add(1);
                let b1 = prev.wrapping_add(self.read8(src));
                prev = b1;
                src = src.wrapping_add(1);
                self.write16(dst, u16::from_le_bytes([b0, b1]));
                dst = dst.wrapping_add(2);
                i += 2;
            }
        } else {
            for _ in 0..rem {
                prev = prev.wrapping_add(self.read8(src));
                src = src.wrapping_add(1);
                self.write8(dst, prev);
                dst = dst.wrapping_add(1);
            }
        }
    }

    fn swi_diff16(&mut self) {
        let mut src = self.cpu.r[0];
        let mut dst = self.cpu.r[1];
        let header = self.read32(src);
        src = src.wrapping_add(4);
        let rem = (header >> 8) as usize;
        let mut prev = 0u16;
        let mut i = 0;
        while i + 1 < rem {
            prev = prev.wrapping_add(self.read16(src));
            src = src.wrapping_add(2);
            self.write16(dst, prev);
            dst = dst.wrapping_add(2);
            i += 2;
        }
    }
}
