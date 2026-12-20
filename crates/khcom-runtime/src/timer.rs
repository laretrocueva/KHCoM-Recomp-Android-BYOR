// GBA Timers 0-3 (Prescalers, Cascade, IRQ, Sound FIFO clocking)

use crate::mem::{IRQ_TIMER0, IRQ_TIMER1, IRQ_TIMER2, IRQ_TIMER3};

const PRESCALERS: [u32; 4] = [1, 64, 256, 1024];

#[derive(Clone, Default)]
pub struct Timer {
    pub reload: u16,
    pub counter: u16,
    pub ctrl: u16,
    pub sub_cycles: u32,
}

#[derive(Clone, Default)]
pub struct Timers {
    pub t: [Timer; 4],
}

impl Timers {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn write_reload(&mut self, idx: usize, val: u16) {
        self.t[idx].reload = val;
    }

    pub fn write_ctrl(&mut self, idx: usize, val: u16) {
        let was_en = (self.t[idx].ctrl & 0x80) != 0;
        let now_en = (val & 0x80) != 0;
        self.t[idx].ctrl = val;
        if !was_en && now_en {
            self.t[idx].counter = self.t[idx].reload;
            self.t[idx].sub_cycles = 0;
        }
    }

    pub fn read_counter(&self, idx: usize) -> u16 {
        self.t[idx].counter
    }

    pub fn read_ctrl(&self, idx: usize) -> u16 {
        self.t[idx].ctrl
    }

    /// Step all 4 timers by `cycles`.
    /// Returns `(irq_flags, timer0_overflows, timer1_overflows)`.
    pub fn step(&mut self, cycles: u32) -> (u16, u32, u32) {
        let mut irqs = 0u16;
        let mut prev_ovf = 0u32;
        let mut t0_ovf = 0u32;
        let mut t1_ovf = 0u32;

        for i in 0..4 {
            let ctrl = self.t[i].ctrl;
            let enabled = (ctrl & 0x80) != 0;
            let cascade = i > 0 && (ctrl & 0x04) != 0;

            let ticks = if !enabled {
                0
            } else if cascade {
                prev_ovf
            } else {
                let prescale = PRESCALERS[(ctrl & 3) as usize];
                let total = self.t[i].sub_cycles + cycles;
                self.t[i].sub_cycles = total % prescale;
                total / prescale
            };

            let mut overflows = 0u32;
            if ticks > 0 {
                let reload = self.t[i].reload as u32;
                let mut cur = self.t[i].counter as u32 + ticks;
                if cur >= 0x10000 {
                    let period = (0x10000 - reload).max(1);
                    let rem = cur - 0x10000;
                    overflows = 1 + rem / period;
                    cur = reload + (rem % period);
                }
                self.t[i].counter = cur as u16;
            }

            if overflows > 0 && (ctrl & 0x40) != 0 {
                irqs |= match i {
                    0 => IRQ_TIMER0,
                    1 => IRQ_TIMER1,
                    2 => IRQ_TIMER2,
                    _ => IRQ_TIMER3,
                };
            }

            if i == 0 {
                t0_ovf = overflows;
            } else if i == 1 {
                t1_ovf = overflows;
            }
            prev_ovf = overflows;
        }

        (irqs, t0_ovf, t1_ovf)
    }
}
