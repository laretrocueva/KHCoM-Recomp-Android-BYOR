// ARM7TDMI 16-bit Thumb Instruction Executor

use crate::cpu::FLAG_T;
use crate::Gba;

impl Gba {
    pub fn exec_thumb(&mut self, instr: u16) -> u32 {
        let top3 = instr >> 13;
        match top3 {
            0b000 => {
                let op = (instr >> 11) & 3;
                let rd = (instr & 7) as usize;
                let rs = ((instr >> 3) & 7) as usize;
                if op == 3 {
                    // Format 2: Add/Subtract
                    let imm = (instr & (1 << 10)) != 0;
                    let sub = (instr & (1 << 9)) != 0;
                    let rn_imm = ((instr >> 6) & 7) as u32;
                    let op2 = if imm { rn_imm } else { self.cpu.r[rn_imm as usize] };
                    let a = self.cpu.r[rs];
                    self.cpu.r[rd] = if sub {
                        self.cpu.sub_with_flags(a, op2, true, true)
                    } else {
                        self.cpu.add_with_flags(a, op2, false, true)
                    };
                } else {
                    // Format 1: Move shifted register
                    let off = ((instr >> 6) & 0x1F) as u32;
                    let val = self.cpu.r[rs];
                    let res = match op {
                        0 => {
                            if off != 0 {
                                self.cpu.set_c(((val >> (32 - off)) & 1) != 0);
                                val << off
                            } else {
                                val
                            }
                        }
                        1 => {
                            if off == 0 {
                                self.cpu.set_c((val & 0x8000_0000) != 0);
                                0
                            } else {
                                self.cpu.set_c(((val >> (off - 1)) & 1) != 0);
                                val >> off
                            }
                        }
                        _ => {
                            if off == 0 {
                                let neg = (val & 0x8000_0000) != 0;
                                self.cpu.set_c(neg);
                                if neg { 0xFFFF_FFFF } else { 0 }
                            } else {
                                self.cpu.set_c(((val >> (off - 1)) & 1) != 0);
                                ((val as i32) >> off) as u32
                            }
                        }
                    };
                    self.cpu.r[rd] = res;
                    self.cpu.set_nz(res);
                }
                1
            }
            0b001 => {
                // Format 3: Move/Compare/Add/Subtract Immediate
                let op = (instr >> 11) & 3;
                let rd = ((instr >> 8) & 7) as usize;
                let imm = (instr & 0xFF) as u32;
                let a = self.cpu.r[rd];
                match op {
                    0 => {
                        self.cpu.r[rd] = imm;
                        self.cpu.set_nz(imm);
                    }
                    1 => {
                        self.cpu.sub_with_flags(a, imm, true, true);
                    }
                    2 => {
                        self.cpu.r[rd] = self.cpu.add_with_flags(a, imm, false, true);
                    }
                    _ => {
                        self.cpu.r[rd] = self.cpu.sub_with_flags(a, imm, true, true);
                    }
                }
                1
            }
            0b010 => {
                if (instr & 0xFC00) == 0x4000 {
                    // Format 4: ALU Operations
                    let op = (instr >> 6) & 0xF;
                    let rs = ((instr >> 3) & 7) as usize;
                    let rd = (instr & 7) as usize;
                    let a = self.cpu.r[rd];
                    let b = self.cpu.r[rs];
                    match op {
                        0x0 => { let r = a & b; self.cpu.r[rd] = r; self.cpu.set_nz(r); }
                        0x1 => { let r = a ^ b; self.cpu.r[rd] = r; self.cpu.set_nz(r); }
                        0x2 => {
                            let s = b & 0xFF;
                            let r = if s == 0 { a } else if s < 32 {
                                self.cpu.set_c(((a >> (32 - s)) & 1) != 0);
                                a << s
                            } else if s == 32 {
                                self.cpu.set_c((a & 1) != 0);
                                0
                            } else {
                                self.cpu.set_c(false);
                                0
                            };
                            self.cpu.r[rd] = r;
                            self.cpu.set_nz(r);
                        }
                        0x3 => {
                            let s = b & 0xFF;
                            let r = if s == 0 { a } else if s < 32 {
                                self.cpu.set_c(((a >> (s - 1)) & 1) != 0);
                                a >> s
                            } else if s == 32 {
                                self.cpu.set_c((a & 0x8000_0000) != 0);
                                0
                            } else {
                                self.cpu.set_c(false);
                                0
                            };
                            self.cpu.r[rd] = r;
                            self.cpu.set_nz(r);
                        }
                        0x4 => {
                            let s = b & 0xFF;
                            let r = if s == 0 { a } else if s < 32 {
                                self.cpu.set_c(((a >> (s - 1)) & 1) != 0);
                                ((a as i32) >> s) as u32
                            } else {
                                let neg = (a & 0x8000_0000) != 0;
                                self.cpu.set_c(neg);
                                if neg { 0xFFFF_FFFF } else { 0 }
                            };
                            self.cpu.r[rd] = r;
                            self.cpu.set_nz(r);
                        }
                        0x5 => {
                            let c = self.cpu.flag_c();
                            self.cpu.r[rd] = self.cpu.add_with_flags(a, b, c, true);
                        }
                        0x6 => {
                            let c = self.cpu.flag_c();
                            self.cpu.r[rd] = self.cpu.sub_with_flags(a, b, c, true);
                        }
                        0x7 => {
                            let s = b & 0xFF;
                            let r = if s == 0 {
                                a
                            } else {
                                let s32 = s & 31;
                                if s32 == 0 {
                                    self.cpu.set_c((a & 0x8000_0000) != 0);
                                    a
                                } else {
                                    self.cpu.set_c(((a >> (s32 - 1)) & 1) != 0);
                                    a.rotate_right(s32)
                                }
                            };
                            self.cpu.r[rd] = r;
                            self.cpu.set_nz(r);
                        }
                        0x8 => { self.cpu.set_nz(a & b); }
                        0x9 => { self.cpu.r[rd] = self.cpu.sub_with_flags(0, b, true, true); }
                        0xA => { self.cpu.sub_with_flags(a, b, true, true); }
                        0xB => { self.cpu.add_with_flags(a, b, false, true); }
                        0xC => { let r = a | b; self.cpu.r[rd] = r; self.cpu.set_nz(r); }
                        0xD => { let r = a.wrapping_mul(b); self.cpu.r[rd] = r; self.cpu.set_nz(r); }
                        0xE => { let r = a & !b; self.cpu.r[rd] = r; self.cpu.set_nz(r); }
                        _ => { let r = !b; self.cpu.r[rd] = r; self.cpu.set_nz(r); }
                    }
                    1
                } else if (instr & 0xFC00) == 0x4400 {
                    // Format 5: Hi Register Operations / BX
                    let op = (instr >> 8) & 3;
                    let h1 = ((instr >> 7) & 1) as usize;
                    let h2 = ((instr >> 6) & 1) as usize;
                    let rs = ((instr >> 3) & 7) as usize | (h2 << 3);
                    let rd = (instr & 7) as usize | (h1 << 3);
                    let val_s = if rs == 15 { self.cpu.r[15].wrapping_add(2) } else { self.cpu.r[rs] };
                    let val_d = if rd == 15 { self.cpu.r[15].wrapping_add(2) } else { self.cpu.r[rd] };
                    match op {
                        0 => {
                            let res = val_d.wrapping_add(val_s);
                            if rd == 15 {
                                self.cpu.r[15] = res & !1;
                                return 3;
                            } else {
                                self.cpu.r[rd] = res;
                            }
                        }
                        1 => {
                            self.cpu.sub_with_flags(val_d, val_s, true, true);
                        }
                        2 => {
                            if rd == 15 {
                                self.cpu.r[15] = val_s & !1;
                                return 3;
                            } else {
                                self.cpu.r[rd] = val_s;
                            }
                        }
                        _ => {
                            // BX
                            if (val_s & 1) != 0 {
                                self.cpu.cpsr |= FLAG_T;
                                self.cpu.r[15] = val_s & !1;
                            } else {
                                self.cpu.cpsr &= !FLAG_T;
                                self.cpu.r[15] = val_s & !3;
                            }
                            return 3;
                        }
                    }
                    1
                } else if (instr & 0xF800) == 0x4800 {
                    // Format 6: PC-relative load
                    let rd = ((instr >> 8) & 7) as usize;
                    let off = ((instr & 0xFF) as u32) << 2;
                    let addr = (self.cpu.r[15].wrapping_add(2) & !3).wrapping_add(off);
                    self.cpu.r[rd] = self.read32(addr);
                    3
                } else {
                    // Format 7 & 8: Load/store with register offset / sign-extended
                    let ro = ((instr >> 6) & 7) as usize;
                    let rb = ((instr >> 3) & 7) as usize;
                    let rd = (instr & 7) as usize;
                    let addr = self.cpu.r[rb].wrapping_add(self.cpu.r[ro]);
                    if (instr & (1 << 9)) == 0 {
                        // Format 7
                        let load = (instr & (1 << 11)) != 0;
                        let byte = (instr & (1 << 10)) != 0;
                        if load {
                            self.cpu.r[rd] = if byte { self.read8(addr) as u32 } else { self.read32_rot(addr) };
                            3
                        } else {
                            if byte { self.write8(addr, self.cpu.r[rd] as u8); } else { self.write32(addr, self.cpu.r[rd]); }
                            2
                        }
                    } else {
                        // Format 8
                        let h = (instr & (1 << 11)) != 0;
                        let s = (instr & (1 << 10)) != 0;
                        match (s, h) {
                            (false, false) => { self.write16(addr, self.cpu.r[rd] as u16); 2 }
                            (false, true) => {
                                let hw = self.read16(addr) as u32;
                                self.cpu.r[rd] = if (addr & 1) != 0 { hw.rotate_right(8) } else { hw };
                                3
                            }
                            (true, false) => {
                                self.cpu.r[rd] = (self.read8(addr) as i8 as i32) as u32;
                                3
                            }
                            (true, true) => {
                                self.cpu.r[rd] = if (addr & 1) != 0 {
                                    (self.read8(addr) as i8 as i32) as u32
                                } else {
                                    (self.read16(addr) as i16 as i32) as u32
                                };
                                3
                            }
                        }
                    }
                }
            }
            0b011 => {
                // Format 9: Load/store with immediate offset
                let byte = (instr & (1 << 12)) != 0;
                let load = (instr & (1 << 11)) != 0;
                let off = ((instr >> 6) & 0x1F) as u32;
                let rb = ((instr >> 3) & 7) as usize;
                let rd = (instr & 7) as usize;
                let addr = self.cpu.r[rb].wrapping_add(if byte { off } else { off << 2 });
                if load {
                    self.cpu.r[rd] = if byte { self.read8(addr) as u32 } else { self.read32_rot(addr) };
                    3
                } else {
                    if byte { self.write8(addr, self.cpu.r[rd] as u8); } else { self.write32(addr, self.cpu.r[rd]); }
                    2
                }
            }
            0b100 => {
                if (instr & (1 << 12)) == 0 {
                    // Format 10: Load/store halfword
                    let load = (instr & (1 << 11)) != 0;
                    let off = (((instr >> 6) & 0x1F) as u32) << 1;
                    let rb = ((instr >> 3) & 7) as usize;
                    let rd = (instr & 7) as usize;
                    let addr = self.cpu.r[rb].wrapping_add(off);
                    if load {
                        let hw = self.read16(addr) as u32;
                        self.cpu.r[rd] = if (addr & 1) != 0 { hw.rotate_right(8) } else { hw };
                        3
                    } else {
                        self.write16(addr, self.cpu.r[rd] as u16);
                        2
                    }
                } else {
                    // Format 11: SP-relative load/store
                    let load = (instr & (1 << 11)) != 0;
                    let rd = ((instr >> 8) & 7) as usize;
                    let off = ((instr & 0xFF) as u32) << 2;
                    let addr = self.cpu.r[13].wrapping_add(off);
                    if load {
                        self.cpu.r[rd] = self.read32_rot(addr);
                        3
                    } else {
                        self.write32(addr, self.cpu.r[rd]);
                        2
                    }
                }
            }
            0b101 => {
                if (instr & (1 << 12)) == 0 {
                    // Format 12: Load address (PC / SP)
                    let sp = (instr & (1 << 11)) != 0;
                    let rd = ((instr >> 8) & 7) as usize;
                    let off = ((instr & 0xFF) as u32) << 2;
                    let base = if sp { self.cpu.r[13] } else { self.cpu.r[15].wrapping_add(2) & !3 };
                    self.cpu.r[rd] = base.wrapping_add(off);
                    1
                } else if (instr & 0xFF00) == 0xB000 {
                    // Format 13: Add offset to SP
                    let sub = (instr & 0x80) != 0;
                    let off = ((instr & 0x7F) as u32) << 2;
                    self.cpu.r[13] = if sub {
                        self.cpu.r[13].wrapping_sub(off)
                    } else {
                        self.cpu.r[13].wrapping_add(off)
                    };
                    1
                } else {
                    // Format 14: Push / Pop registers
                    let pop = (instr & (1 << 11)) != 0;
                    let pc_lr = (instr & (1 << 8)) != 0;
                    let rlist = instr & 0xFF;
                    let mut count = rlist.count_ones() + if pc_lr { 1 } else { 0 };
                    if pop {
                        let mut addr = self.cpu.r[13];
                        for r in 0..8 {
                            if (rlist & (1 << r)) != 0 {
                                self.cpu.r[r] = self.read32(addr);
                                addr = addr.wrapping_add(4);
                            }
                        }
                        if pc_lr {
                            let v = self.read32(addr);
                            addr = addr.wrapping_add(4);
                            self.cpu.r[15] = v & !1;
                        }
                        self.cpu.r[13] = addr;
                    } else {
                        let mut addr = self.cpu.r[13].wrapping_sub(count * 4);
                        self.cpu.r[13] = addr;
                        for r in 0..8 {
                            if (rlist & (1 << r)) != 0 {
                                self.write32(addr, self.cpu.r[r]);
                                addr = addr.wrapping_add(4);
                            }
                        }
                        if pc_lr {
                            self.write32(addr, self.cpu.r[14]);
                        }
                    }
                    count = count.max(1);
                    count + 2
                }
            }
            0b110 => {
                if (instr & (1 << 12)) == 0 {
                    // Format 15: Multiple load/store (LDMIA / STMIA)
                    let load = (instr & (1 << 11)) != 0;
                    let rb = ((instr >> 8) & 7) as usize;
                    let rlist = instr & 0xFF;
                    let mut addr = self.cpu.r[rb];
                    if rlist == 0 {
                        if load {
                            self.cpu.r[15] = self.read32(addr) & !1;
                        } else {
                            self.write32(addr, self.cpu.r[15].wrapping_add(4));
                        }
                        self.cpu.r[rb] = addr.wrapping_add(0x40);
                        return 4;
                    }
                    let count = rlist.count_ones();
                    let final_addr = addr.wrapping_add(count * 4);
                    if load {
                        for r in 0..8 {
                            if (rlist & (1 << r)) != 0 {
                                self.cpu.r[r] = self.read32(addr);
                                addr = addr.wrapping_add(4);
                            }
                        }
                        if (rlist & (1 << rb)) == 0 {
                            self.cpu.r[rb] = final_addr;
                        }
                    } else {
                        let mut first = true;
                        for r in 0..8 {
                            if (rlist & (1 << r)) != 0 {
                                let v = if r == rb && !first { final_addr } else { self.cpu.r[r] };
                                self.write32(addr, v);
                                addr = addr.wrapping_add(4);
                                first = false;
                            }
                        }
                        self.cpu.r[rb] = final_addr;
                    }
                    count + 2
                } else if (instr & 0xFF00) == 0xDF00 {
                    // Format 17: SWI
                    let comment = (instr & 0xFF) as u8;
                    self.handle_swi(comment);
                    3
                } else {
                    // Format 16: Conditional branch
                    let cond = ((instr >> 8) & 0xF) as u32;
                    if self.cpu.cond_passed(cond) {
                        let off = ((instr & 0xFF) as i8 as i32) << 1;
                        self.cpu.r[15] = self.cpu.r[15].wrapping_add(2).wrapping_add(off as u32);
                        3
                    } else {
                        1
                    }
                }
            }
            _ => {
                if (instr & 0xF800) == 0xE000 {
                    // Format 18: Unconditional branch
                    let mut off = (instr & 0x7FF) as i32;
                    if (off & 0x400) != 0 {
                        off |= !0x7FF;
                    }
                    self.cpu.r[15] = self.cpu.r[15].wrapping_add(2).wrapping_add((off << 1) as u32);
                    3
                } else if (instr & 0xF800) == 0xF000 {
                    // Format 19: Long branch with link (prefix)
                    let mut off = (instr & 0x7FF) as i32;
                    if (off & 0x400) != 0 {
                        off |= !0x7FF;
                    }
                    self.cpu.r[14] = self.cpu.r[15].wrapping_add(2).wrapping_add((off << 12) as u32);
                    1
                } else if (instr & 0xF800) == 0xF800 {
                    // Format 19: Long branch with link (suffix)
                    let next_instr = self.cpu.r[15];
                    let off = ((instr & 0x7FF) as u32) << 1;
                    self.cpu.r[15] = self.cpu.r[14].wrapping_add(off);
                    self.cpu.r[14] = next_instr | 1;
                    3
                } else {
                    1
                }
            }
        }
    }
}
