// ARM7TDMI CPU State + Mode Banking + Condition Evaluation + Exception Entry

pub const FLAG_N: u32 = 1 << 31;
pub const FLAG_Z: u32 = 1 << 30;
pub const FLAG_C: u32 = 1 << 29;
pub const FLAG_V: u32 = 1 << 28;
pub const FLAG_I: u32 = 1 << 7;
pub const FLAG_F: u32 = 1 << 6;
pub const FLAG_T: u32 = 1 << 5;

pub const MODE_USR: u32 = 0x10;
pub const MODE_FIQ: u32 = 0x11;
pub const MODE_IRQ: u32 = 0x12;
pub const MODE_SVC: u32 = 0x13;
pub const MODE_ABT: u32 = 0x17;
pub const MODE_UND: u32 = 0x1B;
pub const MODE_SYS: u32 = 0x1F;

#[derive(Clone)]
pub struct Cpu {
    pub r: [u32; 16],
    pub cpsr: u32,
    pub spsr: u32,

    // Banked registers
    pub r_usr: [u32; 7], // r8..r14 for usr/sys
    pub r_fiq: [u32; 7], // r8..r14 for fiq
    pub sp_irq: u32,
    pub lr_irq: u32,
    pub spsr_irq: u32,
    pub sp_svc: u32,
    pub lr_svc: u32,
    pub spsr_svc: u32,
    pub sp_abt: u32,
    pub lr_abt: u32,
    pub spsr_abt: u32,
    pub sp_und: u32,
    pub lr_und: u32,
    pub spsr_und: u32,
    pub spsr_fiq: u32,

    pub in_intr_wait: bool,

    // Static Recompilation telemetry
    pub aot_calls: u64,
    pub aot_instructions: u64,
    pub interp_instructions: u64,
}

impl Cpu {
    pub fn new() -> Self {
        let mut cpu = Self {
            r: [0; 16],
            cpsr: MODE_SYS,
            spsr: 0,
            r_usr: [0; 7],
            r_fiq: [0; 7],
            sp_irq: 0x0300_7FA0,
            lr_irq: 0,
            spsr_irq: 0,
            sp_svc: 0x0300_7FE0,
            lr_svc: 0,
            spsr_svc: 0,
            sp_abt: 0x0300_7FE0,
            lr_abt: 0,
            spsr_abt: 0,
            sp_und: 0x0300_7FE0,
            lr_und: 0,
            spsr_und: 0,
            spsr_fiq: 0,
            in_intr_wait: false,
            aot_calls: 0,
            aot_instructions: 0,
            interp_instructions: 0,
        };
        cpu.r[13] = 0x0300_7F00;
        cpu.r_usr[5] = 0x0300_7F00;
        cpu.r[15] = 0x0800_0000;
        cpu
    }

    #[inline]
    pub fn is_thumb(&self) -> bool {
        (self.cpsr & FLAG_T) != 0
    }

    #[inline]
    pub fn mode(&self) -> u32 {
        self.cpsr & 0x1F
    }

    #[inline]
    pub fn flag_n(&self) -> bool {
        (self.cpsr & FLAG_N) != 0
    }
    #[inline]
    pub fn flag_z(&self) -> bool {
        (self.cpsr & FLAG_Z) != 0
    }
    #[inline]
    pub fn flag_c(&self) -> bool {
        (self.cpsr & FLAG_C) != 0
    }
    #[inline]
    pub fn flag_v(&self) -> bool {
        (self.cpsr & FLAG_V) != 0
    }

    #[inline]
    pub fn set_nz(&mut self, val: u32) {
        self.cpsr &= !(FLAG_N | FLAG_Z);
        if (val & 0x8000_0000) != 0 {
            self.cpsr |= FLAG_N;
        }
        if val == 0 {
            self.cpsr |= FLAG_Z;
        }
    }

    #[inline]
    pub fn set_c(&mut self, c: bool) {
        if c {
            self.cpsr |= FLAG_C;
        } else {
            self.cpsr &= !FLAG_C;
        }
    }

    #[inline]
    pub fn set_v(&mut self, v: bool) {
        if v {
            self.cpsr |= FLAG_V;
        } else {
            self.cpsr &= !FLAG_V;
        }
    }

    #[inline]
    pub fn cond_passed(&self, cond: u32) -> bool {
        match cond {
            0x0 => self.flag_z(),                                  // EQ
            0x1 => !self.flag_z(),                                 // NE
            0x2 => self.flag_c(),                                  // CS/HS
            0x3 => !self.flag_c(),                                 // CC/LO
            0x4 => self.flag_n(),                                  // MI
            0x5 => !self.flag_n(),                                 // PL
            0x6 => self.flag_v(),                                  // VS
            0x7 => !self.flag_v(),                                 // VC
            0x8 => self.flag_c() && !self.flag_z(),                // HI
            0x9 => !self.flag_c() || self.flag_z(),                // LS
            0xA => self.flag_n() == self.flag_v(),                 // GE
            0xB => self.flag_n() != self.flag_v(),                 // LT
            0xC => !self.flag_z() && (self.flag_n() == self.flag_v()), // GT
            0xD => self.flag_z() || (self.flag_n() != self.flag_v()),  // LE
            0xE => true,                                           // AL
            _ => false,
        }
    }

    pub fn switch_mode(&mut self, new_mode: u32) {
        let old_mode = self.cpsr & 0x1F;
        if old_mode == new_mode {
            return;
        }
        // Save current banked registers
        match old_mode {
            MODE_USR | MODE_SYS => {
                for i in 0..7 {
                    self.r_usr[i] = self.r[8 + i];
                }
            }
            MODE_FIQ => {
                for i in 0..7 {
                    self.r_fiq[i] = self.r[8 + i];
                }
                self.spsr_fiq = self.spsr;
            }
            MODE_IRQ => {
                self.r_usr[..5].copy_from_slice(&self.r[8..13]);
                self.sp_irq = self.r[13];
                self.lr_irq = self.r[14];
                self.spsr_irq = self.spsr;
            }
            MODE_SVC => {
                self.r_usr[..5].copy_from_slice(&self.r[8..13]);
                self.sp_svc = self.r[13];
                self.lr_svc = self.r[14];
                self.spsr_svc = self.spsr;
            }
            MODE_ABT => {
                self.r_usr[..5].copy_from_slice(&self.r[8..13]);
                self.sp_abt = self.r[13];
                self.lr_abt = self.r[14];
                self.spsr_abt = self.spsr;
            }
            MODE_UND => {
                self.r_usr[..5].copy_from_slice(&self.r[8..13]);
                self.sp_und = self.r[13];
                self.lr_und = self.r[14];
                self.spsr_und = self.spsr;
            }
            _ => {}
        }

        // Load new banked registers
        match new_mode {
            MODE_USR | MODE_SYS => {
                for i in 0..7 {
                    self.r[8 + i] = self.r_usr[i];
                }
                self.spsr = 0;
            }
            MODE_FIQ => {
                for i in 0..7 {
                    self.r[8 + i] = self.r_fiq[i];
                }
                self.spsr = self.spsr_fiq;
            }
            MODE_IRQ => {
                self.r[8..13].copy_from_slice(&self.r_usr[..5]);
                self.r[13] = self.sp_irq;
                self.r[14] = self.lr_irq;
                self.spsr = self.spsr_irq;
            }
            MODE_SVC => {
                self.r[8..13].copy_from_slice(&self.r_usr[..5]);
                self.r[13] = self.sp_svc;
                self.r[14] = self.lr_svc;
                self.spsr = self.spsr_svc;
            }
            MODE_ABT => {
                self.r[8..13].copy_from_slice(&self.r_usr[..5]);
                self.r[13] = self.sp_abt;
                self.r[14] = self.lr_abt;
                self.spsr = self.spsr_abt;
            }
            MODE_UND => {
                self.r[8..13].copy_from_slice(&self.r_usr[..5]);
                self.r[13] = self.sp_und;
                self.r[14] = self.lr_und;
                self.spsr = self.spsr_und;
            }
            _ => {}
        }

        self.cpsr = (self.cpsr & !0x1F) | (new_mode & 0x1F);
    }

    pub fn set_cpsr(&mut self, val: u32) {
        let new_mode = val & 0x1F;
        self.switch_mode(new_mode);
        self.cpsr = val;
    }

    pub fn enter_irq(&mut self) {
        let old_cpsr = self.cpsr;
        let ret_addr = self.r[15].wrapping_add(4);
        self.switch_mode(MODE_IRQ);
        self.spsr = old_cpsr;
        self.r[14] = ret_addr;
        self.cpsr = (self.cpsr & !FLAG_T) | FLAG_I;
        self.r[15] = 0x0000_0018;
    }

    #[inline]
    pub fn add_with_flags(&mut self, a: u32, b: u32, carry: bool, set_flags: bool) -> u32 {
        let c = if carry { 1u64 } else { 0u64 };
        let res64 = (a as u64) + (b as u64) + c;
        let res = res64 as u32;
        if set_flags {
            self.set_nz(res);
            self.set_c(res64 > 0xFFFF_FFFF);
            let overflow = ((!(a ^ b)) & (a ^ res) & 0x8000_0000) != 0;
            self.set_v(overflow);
        }
        res
    }

    #[inline]
    pub fn sub_with_flags(&mut self, a: u32, b: u32, carry: bool, set_flags: bool) -> u32 {
        let borrow = if carry { 0u64 } else { 1u64 };
        let res64 = (a as u64).wrapping_sub(b as u64).wrapping_sub(borrow);
        let res = res64 as u32;
        if set_flags {
            self.set_nz(res);
            self.set_c((a as u64) >= (b as u64) + borrow);
            let overflow = ((a ^ b) & (a ^ res) & 0x8000_0000) != 0;
            self.set_v(overflow);
        }
        res
    }
}
