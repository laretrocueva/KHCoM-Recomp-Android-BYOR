// GBA DMA Channels 0-3 (Immediate, VBlank, HBlank, Sound FIFO Special)

#[derive(Clone, Default)]
pub struct DmaChannel {
    pub sad: u32,
    pub dad: u32,
    pub cnt_l: u16,
    pub cnt_h: u16,

    // Latched internal registers
    pub int_src: u32,
    pub int_dst: u32,
    pub int_cnt: u32,
}

#[derive(Clone, Default)]
pub struct DmaController {
    pub ch: [DmaChannel; 4],
}

impl DmaController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn write_sad(&mut self, idx: usize, val: u32) {
        let mask = if idx == 0 { 0x07FF_FFFF } else { 0x0FFF_FFFF };
        self.ch[idx].sad = val & mask;
    }

    pub fn write_dad(&mut self, idx: usize, val: u32) {
        let mask = if idx == 3 { 0x0FFF_FFFF } else { 0x07FF_FFFF };
        self.ch[idx].dad = val & mask;
    }

    pub fn write_cnt_l(&mut self, idx: usize, val: u16) {
        self.ch[idx].cnt_l = val;
    }

    /// Returns true if immediate DMA should trigger right now
    pub fn write_cnt_h(&mut self, idx: usize, val: u16) -> bool {
        let was_enabled = (self.ch[idx].cnt_h & 0x8000) != 0;
        self.ch[idx].cnt_h = val;
        let now_enabled = (val & 0x8000) != 0;
        if !was_enabled && now_enabled {
            self.ch[idx].int_src = self.ch[idx].sad;
            self.ch[idx].int_dst = self.ch[idx].dad;
            let raw_cnt = self.ch[idx].cnt_l as u32;
            self.ch[idx].int_cnt = if raw_cnt == 0 {
                if idx == 3 { 0x10000 } else { 0x4000 }
            } else if idx == 3 {
                raw_cnt
            } else {
                raw_cnt & 0x3FFF
            };
            let timing = (val >> 12) & 3;
            return timing == 0;
        }
        false
    }

    pub fn read_cnt_h(&self, idx: usize) -> u16 {
        self.ch[idx].cnt_h
    }
}
