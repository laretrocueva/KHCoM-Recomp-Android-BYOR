// ARM7TDMI 32-bit ARM Instruction Executor

use crate::cpu::{FLAG_C, FLAG_T, MODE_SYS, MODE_USR};
use crate::Gba;

impl Gba {
    pub fn exec_arm(&mut self, instr: u32) -> u32 {
        let cond = instr >> 28;
        if cond != 0xE && !self.cpu.cond_passed(cond) {
            return 1;
        }

        // Branch and Exchange (BX): xxxx 0001 0010 1111 1111 1111 0001 Rn
        if (instr & 0x0FFF_FFF0) == 0x012F_FF10 {
            let rn = (instr & 0xF) as usize;
            let addr = if rn == 15 { self.cpu.r[15].wrapping_add(4) } else { self.cpu.r[rn] };
            if (addr & 1) != 0 {
                self.cpu.cpsr |= FLAG_T;
                self.cpu.r[15] = addr & !1;
            } else {
                self.cpu.cpsr &= !FLAG_T;
                self.cpu.r[15] = addr & !3;
            }
            return 3;
        }

        // Branch / Branch with Link (B / BL)
        if (instr & 0x0E00_0000) == 0x0A00_0000 {
            let link = (instr & 0x0100_0000) != 0;
            if link {
                self.cpu.r[14] = self.cpu.r[15];
            }
            let mut off = (instr & 0x00FF_FFFF) as i32;
            if (off & 0x0080_0000) != 0 {
                off |= !0x00FF_FFFF;
            }
            let pc_plus_8 = self.cpu.r[15].wrapping_add(4);
            self.cpu.r[15] = pc_plus_8.wrapping_add((off << 2) as u32);
            return 3;
        }

        // Software Interrupt (SWI)
        if (instr & 0x0F00_0000) == 0x0F00_0000 {
            let comment = ((instr >> 16) & 0xFF) as u8;
            self.handle_swi(comment);
            return 3;
        }

        // Single Data Swap (SWP / SWPB)
        if (instr & 0x0FB0_0FF0) == 0x0100_0090 {
            let byte = (instr & (1 << 22)) != 0;
            let rn = ((instr >> 16) & 0xF) as usize;
            let rd = ((instr >> 12) & 0xF) as usize;
            let rm = (instr & 0xF) as usize;
            let addr = self.cpu.r[rn];
            if byte {
                let tmp = self.read8(addr) as u32;
                self.write8(addr, self.cpu.r[rm] as u8);
                self.cpu.r[rd] = tmp;
            } else {
                let tmp = self.read32_rot(addr);
                self.write32(addr, self.cpu.r[rm]);
                self.cpu.r[rd] = tmp;
            }
            return 4;
        }

        // Multiply / Multiply-Accumulate (MUL / MLA)
        if (instr & 0x0FC0_00F0) == 0x0000_0090 {
            let acc = (instr & (1 << 21)) != 0;
            let s = (instr & (1 << 20)) != 0;
            let rd = ((instr >> 16) & 0xF) as usize;
            let rn = ((instr >> 12) & 0xF) as usize;
            let rs = ((instr >> 8) & 0xF) as usize;
            let rm = (instr & 0xF) as usize;
            let mut res = self.cpu.r[rm].wrapping_mul(self.cpu.r[rs]);
            if acc {
                res = res.wrapping_add(self.cpu.r[rn]);
            }
            self.cpu.r[rd] = res;
            if s {
                self.cpu.set_nz(res);
            }
            return 3;
        }

        // Multiply Long (UMULL / UMLAL / SMULL / SMLAL)
        if (instr & 0x0F80_00F0) == 0x0080_0090 {
            let signed = (instr & (1 << 22)) != 0;
            let acc = (instr & (1 << 21)) != 0;
            let s = (instr & (1 << 20)) != 0;
            let rd_hi = ((instr >> 16) & 0xF) as usize;
            let rd_lo = ((instr >> 12) & 0xF) as usize;
            let rs = ((instr >> 8) & 0xF) as usize;
            let rm = (instr & 0xF) as usize;

            let mut res: u64 = if signed {
                ((self.cpu.r[rm] as i32 as i64).wrapping_mul(self.cpu.r[rs] as i32 as i64)) as u64
            } else {
                (self.cpu.r[rm] as u64).wrapping_mul(self.cpu.r[rs] as u64)
            };
            if acc {
                let prev = ((self.cpu.r[rd_hi] as u64) << 32) | (self.cpu.r[rd_lo] as u64);
                res = res.wrapping_add(prev);
            }
            self.cpu.r[rd_lo] = res as u32;
            self.cpu.r[rd_hi] = (res >> 32) as u32;
            if s {
                self.cpu.cpsr &= !(crate::cpu::FLAG_N | crate::cpu::FLAG_Z);
                if (res & (1u64 << 63)) != 0 {
                    self.cpu.cpsr |= crate::cpu::FLAG_N;
                }
                if res == 0 {
                    self.cpu.cpsr |= crate::cpu::FLAG_Z;
                }
            }
            return 4;
        }

        // Halfword / Signed Byte Data Transfer
        if (instr & 0x0E00_0090) == 0x0000_0090 && ((instr >> 5) & 3) != 0 {
            return self.arm_halfword_transfer(instr);
        }

        // PSR Transfer (MRS / MSR)
        if (instr & 0x0FBF_0FFF) == 0x010F_0000 {
            // MRS
            let use_spsr = (instr & (1 << 22)) != 0;
            let rd = ((instr >> 12) & 0xF) as usize;
            self.cpu.r[rd] = if use_spsr { self.cpu.spsr } else { self.cpu.cpsr };
            return 1;
        }
        if (instr & 0x0DB0_F000) == 0x0120_F000 && ((instr & (1 << 25)) != 0 || (instr & 0x0000_0FF0) == 0) {
            // MSR
            let imm = (instr & (1 << 25)) != 0;
            let use_spsr = (instr & (1 << 22)) != 0;
            let field_mask = (instr >> 16) & 0xF;
            let val = if imm {
                let rot = ((instr >> 8) & 0xF) * 2;
                (instr & 0xFF).rotate_right(rot)
            } else {
                self.cpu.r[(instr & 0xF) as usize]
            };
            let mut mask = 0u32;
            if (field_mask & 1) != 0 {
                mask |= 0x0000_00FF;
            }
            if (field_mask & 2) != 0 {
                mask |= 0x0000_FF00;
            }
            if (field_mask & 4) != 0 {
                mask |= 0x00FF_0000;
            }
            if (field_mask & 8) != 0 {
                mask |= 0xFF00_0000;
            }
            if use_spsr {
                let cur = self.cpu.spsr;
                self.cpu.spsr = (cur & !mask) | (val & mask);
            } else {
                if self.cpu.mode() == MODE_USR {
                    mask &= 0xFF00_0000;
                }
                let next = (self.cpu.cpsr & !mask) | (val & mask);
                self.cpu.set_cpsr(next);
            }
            return 1;
        }

        // Data Processing
        if (instr & 0x0C00_0000) == 0x0000_0000 {
            return self.arm_data_proc(instr);
        }

        // Single Data Transfer (LDR / STR)
        if (instr & 0x0C00_0000) == 0x0400_0000 {
            return self.arm_single_transfer(instr);
        }

        // Block Data Transfer (LDM / STM)
        if (instr & 0x0E00_0000) == 0x0800_0000 {
            return self.arm_block_transfer(instr);
        }

        1
    }

    fn arm_data_proc(&mut self, instr: u32) -> u32 {
        let imm = (instr & (1 << 25)) != 0;
        let opcode = (instr >> 21) & 0xF;
        let s = (instr & (1 << 20)) != 0;
        let rn = ((instr >> 16) & 0xF) as usize;
        let rd = ((instr >> 12) & 0xF) as usize;

        let mut shifter_carry = self.cpu.flag_c();
        let mut rn_extra = 4u32;

        let op2 = if imm {
            let rot = ((instr >> 8) & 0xF) * 2;
            let v = (instr & 0xFF).rotate_right(rot);
            if rot != 0 {
                shifter_carry = (v & 0x8000_0000) != 0;
            }
            v
        } else {
            let rm = (instr & 0xF) as usize;
            let shift_type = (instr >> 5) & 3;
            let reg_shift = (instr & (1 << 4)) != 0;
            if reg_shift {
                rn_extra = 8;
                let rs = ((instr >> 8) & 0xF) as usize;
                let amount = self.cpu.r[rs] & 0xFF;
                let rm_val = if rm == 15 { self.cpu.r[15].wrapping_add(8) } else { self.cpu.r[rm] };
                self.barrel_shift_reg(rm_val, shift_type, amount, &mut shifter_carry)
            } else {
                let amount = (instr >> 7) & 0x1F;
                let rm_val = if rm == 15 { self.cpu.r[15].wrapping_add(4) } else { self.cpu.r[rm] };
                self.barrel_shift_imm(rm_val, shift_type, amount, &mut shifter_carry)
            }
        };

        let op1 = if rn == 15 {
            self.cpu.r[15].wrapping_add(rn_extra)
        } else {
            self.cpu.r[rn]
        };

        let set_flags = s && rd != 15;
        let carry_in = self.cpu.flag_c();

        let result: Option<u32> = match opcode {
            0x0 => {
                let r = op1 & op2;
                if set_flags { self.cpu.set_nz(r); self.cpu.set_c(shifter_carry); }
                Some(r)
            }
            0x1 => {
                let r = op1 ^ op2;
                if set_flags { self.cpu.set_nz(r); self.cpu.set_c(shifter_carry); }
                Some(r)
            }
            0x2 => Some(self.cpu.sub_with_flags(op1, op2, true, set_flags)),
            0x3 => Some(self.cpu.sub_with_flags(op2, op1, true, set_flags)),
            0x4 => Some(self.cpu.add_with_flags(op1, op2, false, set_flags)),
            0x5 => Some(self.cpu.add_with_flags(op1, op2, carry_in, set_flags)),
            0x6 => Some(self.cpu.sub_with_flags(op1, op2, carry_in, set_flags)),
            0x7 => Some(self.cpu.sub_with_flags(op2, op1, carry_in, set_flags)),
            0x8 => {
                let r = op1 & op2;
                self.cpu.set_nz(r);
                self.cpu.set_c(shifter_carry);
                None
            }
            0x9 => {
                let r = op1 ^ op2;
                self.cpu.set_nz(r);
                self.cpu.set_c(shifter_carry);
                None
            }
            0xA => {
                self.cpu.sub_with_flags(op1, op2, true, true);
                None
            }
            0xB => {
                self.cpu.add_with_flags(op1, op2, false, true);
                None
            }
            0xC => {
                let r = op1 | op2;
                if set_flags { self.cpu.set_nz(r); self.cpu.set_c(shifter_carry); }
                Some(r)
            }
            0xD => {
                let r = op2;
                if set_flags { self.cpu.set_nz(r); self.cpu.set_c(shifter_carry); }
                Some(r)
            }
            0xE => {
                let r = op1 & !op2;
                if set_flags { self.cpu.set_nz(r); self.cpu.set_c(shifter_carry); }
                Some(r)
            }
            0xF => {
                let r = !op2;
                if set_flags { self.cpu.set_nz(r); self.cpu.set_c(shifter_carry); }
                Some(r)
            }
            _ => None,
        };

        if let Some(val) = result {
            if rd == 15 {
                if s {
                    let spsr = self.cpu.spsr;
                    self.cpu.set_cpsr(spsr);
                }
                self.cpu.r[15] = if self.cpu.is_thumb() { val & !1 } else { val & !3 };
                return 3;
            } else {
                self.cpu.r[rd] = val;
            }
        }
        1
    }

    fn barrel_shift_imm(&self, val: u32, stype: u32, amount: u32, carry: &mut bool) -> u32 {
        match stype {
            0 => {
                // LSL
                if amount == 0 {
                    val
                } else {
                    *carry = ((val >> (32 - amount)) & 1) != 0;
                    val << amount
                }
            }
            1 => {
                // LSR
                if amount == 0 {
                    *carry = (val & 0x8000_0000) != 0;
                    0
                } else {
                    *carry = ((val >> (amount - 1)) & 1) != 0;
                    val >> amount
                }
            }
            2 => {
                // ASR
                if amount == 0 {
                    let neg = (val & 0x8000_0000) != 0;
                    *carry = neg;
                    if neg { 0xFFFF_FFFF } else { 0 }
                } else {
                    *carry = ((val >> (amount - 1)) & 1) != 0;
                    ((val as i32) >> amount) as u32
                }
            }
            _ => {
                // ROR / RRX
                if amount == 0 {
                    let old_c = if (self.cpu.cpsr & FLAG_C) != 0 { 1u32 << 31 } else { 0 };
                    *carry = (val & 1) != 0;
                    old_c | (val >> 1)
                } else {
                    *carry = ((val >> (amount - 1)) & 1) != 0;
                    val.rotate_right(amount)
                }
            }
        }
    }

    fn barrel_shift_reg(&self, val: u32, stype: u32, amount: u32, carry: &mut bool) -> u32 {
        if amount == 0 {
            return val;
        }
        match stype {
            0 => {
                if amount < 32 {
                    *carry = ((val >> (32 - amount)) & 1) != 0;
                    val << amount
                } else if amount == 32 {
                    *carry = (val & 1) != 0;
                    0
                } else {
                    *carry = false;
                    0
                }
            }
            1 => {
                if amount < 32 {
                    *carry = ((val >> (amount - 1)) & 1) != 0;
                    val >> amount
                } else if amount == 32 {
                    *carry = (val & 0x8000_0000) != 0;
                    0
                } else {
                    *carry = false;
                    0
                }
            }
            2 => {
                if amount < 32 {
                    *carry = ((val >> (amount - 1)) & 1) != 0;
                    ((val as i32) >> amount) as u32
                } else {
                    let neg = (val & 0x8000_0000) != 0;
                    *carry = neg;
                    if neg { 0xFFFF_FFFF } else { 0 }
                }
            }
            _ => {
                let a = amount & 31;
                if a == 0 {
                    *carry = (val & 0x8000_0000) != 0;
                    val
                } else {
                    *carry = ((val >> (a - 1)) & 1) != 0;
                    val.rotate_right(a)
                }
            }
        }
    }

    fn arm_single_transfer(&mut self, instr: u32) -> u32 {
        let reg_off = (instr & (1 << 25)) != 0;
        let pre = (instr & (1 << 24)) != 0;
        let up = (instr & (1 << 23)) != 0;
        let byte = (instr & (1 << 22)) != 0;
        let writeback = (instr & (1 << 21)) != 0;
        let load = (instr & (1 << 20)) != 0;
        let rn = ((instr >> 16) & 0xF) as usize;
        let rd = ((instr >> 12) & 0xF) as usize;

        let offset = if !reg_off {
            instr & 0xFFF
        } else {
            let rm = (instr & 0xF) as usize;
            let stype = (instr >> 5) & 3;
            let amount = (instr >> 7) & 0x1F;
            let mut dummy_c = self.cpu.flag_c();
            self.barrel_shift_imm(self.cpu.r[rm], stype, amount, &mut dummy_c)
        };

        let base = if rn == 15 { self.cpu.r[15].wrapping_add(4) } else { self.cpu.r[rn] };
        let indexed = if up { base.wrapping_add(offset) } else { base.wrapping_sub(offset) };
        let addr = if pre { indexed } else { base };

        if load {
            let val = if byte {
                self.read8(addr) as u32
            } else {
                self.read32_rot(addr)
            };
            if (!pre || writeback) && rn != rd && rn != 15 {
                self.cpu.r[rn] = indexed;
            }
            if rd == 15 {
                self.cpu.r[15] = val & !3;
                return 5;
            } else {
                self.cpu.r[rd] = val;
            }
            3
        } else {
            let val = if rd == 15 { self.cpu.r[15].wrapping_add(8) } else { self.cpu.r[rd] };
            if byte {
                self.write8(addr, val as u8);
            } else {
                self.write32(addr, val);
            }
            if (!pre || writeback) && rn != 15 {
                self.cpu.r[rn] = indexed;
            }
            2
        }
    }

    fn arm_halfword_transfer(&mut self, instr: u32) -> u32 {
        let pre = (instr & (1 << 24)) != 0;
        let up = (instr & (1 << 23)) != 0;
        let imm = (instr & (1 << 22)) != 0;
        let writeback = (instr & (1 << 21)) != 0;
        let load = (instr & (1 << 20)) != 0;
        let rn = ((instr >> 16) & 0xF) as usize;
        let rd = ((instr >> 12) & 0xF) as usize;
        let sh = (instr >> 5) & 3;

        let offset = if imm {
            ((instr >> 4) & 0xF0) | (instr & 0xF)
        } else {
            self.cpu.r[(instr & 0xF) as usize]
        };

        let base = if rn == 15 { self.cpu.r[15].wrapping_add(4) } else { self.cpu.r[rn] };
        let indexed = if up { base.wrapping_add(offset) } else { base.wrapping_sub(offset) };
        let addr = if pre { indexed } else { base };

        if load {
            let val = match sh {
                1 => {
                    // LDRH (unaligned rotates right by 8)
                    let hw = self.read16(addr) as u32;
                    if (addr & 1) != 0 { hw.rotate_right(8) } else { hw }
                }
                2 => {
                    // LDRSB
                    (self.read8(addr) as i8 as i32) as u32
                }
                3 => {
                    // LDRSH
                    if (addr & 1) != 0 {
                        (self.read8(addr) as i8 as i32) as u32
                    } else {
                        (self.read16(addr) as i16 as i32) as u32
                    }
                }
                _ => 0,
            };
            if (!pre || writeback) && rn != rd && rn != 15 {
                self.cpu.r[rn] = indexed;
            }
            if rd == 15 {
                self.cpu.r[15] = val & !3;
                return 5;
            } else {
                self.cpu.r[rd] = val;
            }
            3
        } else {
            // STRH
            let val = if rd == 15 { self.cpu.r[15].wrapping_add(8) } else { self.cpu.r[rd] };
            self.write16(addr, val as u16);
            if (!pre || writeback) && rn != 15 {
                self.cpu.r[rn] = indexed;
            }
            2
        }
    }

    fn arm_block_transfer(&mut self, instr: u32) -> u32 {
        let pre = (instr & (1 << 24)) != 0;
        let up = (instr & (1 << 23)) != 0;
        let psr_force_usr = (instr & (1 << 22)) != 0;
        let writeback = (instr & (1 << 21)) != 0;
        let load = (instr & (1 << 20)) != 0;
        let rn = ((instr >> 16) & 0xF) as usize;
        let rlist = instr & 0xFFFF;

        let base = self.cpu.r[rn];
        if rlist == 0 {
            if load {
                let v = self.read32(base);
                self.cpu.r[15] = v & !3;
            } else {
                let v = self.cpu.r[15].wrapping_add(8);
                self.write32(base, v);
            }
            self.cpu.r[rn] = if up { base.wrapping_add(0x40) } else { base.wrapping_sub(0x40) };
            return 4;
        }

        let count = rlist.count_ones();
        let total = count * 4;
        let final_base = if up { base.wrapping_add(total) } else { base.wrapping_sub(total) };
        let mut addr = if up {
            if pre { base.wrapping_add(4) } else { base }
        } else if pre {
            base.wrapping_sub(total)
        } else {
            base.wrapping_sub(total).wrapping_add(4)
        };

        let load_pc = (rlist & (1 << 15)) != 0;
        let switch_usr = psr_force_usr && (!load || !load_pc);
        let saved_mode = self.cpu.mode();
        if switch_usr && saved_mode != MODE_USR && saved_mode != MODE_SYS {
            self.cpu.switch_mode(MODE_USR);
        }

        if load {
            for r in 0..16 {
                if (rlist & (1 << r)) != 0 {
                    let v = self.read32(addr);
                    addr = addr.wrapping_add(4);
                    if r == 15 {
                        if psr_force_usr {
                            let spsr = self.cpu.spsr;
                            self.cpu.set_cpsr(spsr);
                        }
                        self.cpu.r[15] = if self.cpu.is_thumb() { v & !1 } else { v & !3 };
                    } else {
                        self.cpu.r[r] = v;
                    }
                }
            }
            if switch_usr && saved_mode != MODE_USR && saved_mode != MODE_SYS {
                self.cpu.switch_mode(saved_mode);
            }
            if writeback && (rlist & (1 << rn)) == 0 {
                self.cpu.r[rn] = final_base;
            }
        } else {
            let mut first = true;
            for r in 0..16 {
                if (rlist & (1 << r)) != 0 {
                    let v = if r == 15 {
                        self.cpu.r[15].wrapping_add(8)
                    } else if r == rn && !first && writeback {
                        final_base
                    } else {
                        self.cpu.r[r]
                    };
                    self.write32(addr, v);
                    addr = addr.wrapping_add(4);
                    first = false;
                }
            }
            if switch_usr && saved_mode != MODE_USR && saved_mode != MODE_SYS {
                self.cpu.switch_mode(saved_mode);
            }
            if writeback {
                self.cpu.r[rn] = final_base;
            }
        }

        count + 2
    }
}
