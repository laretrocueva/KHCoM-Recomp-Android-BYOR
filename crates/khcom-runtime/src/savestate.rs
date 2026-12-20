// Full binary Save State serialization for KH:CoM Recomp

use crate::Gba;

const MAGIC: &[u8; 8] = b"KHCOMST1";

struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    fn new() -> Self {
        Self { buf: Vec::with_capacity(420 * 1024) }
    }
    fn u8(&mut self, v: u8) { self.buf.push(v); }
    fn bool(&mut self, v: bool) { self.buf.push(if v { 1 } else { 0 }); }
    fn u16(&mut self, v: u16) { self.buf.extend_from_slice(&v.to_le_bytes()); }
    fn i16(&mut self, v: i16) { self.buf.extend_from_slice(&v.to_le_bytes()); }
    fn u32(&mut self, v: u32) { self.buf.extend_from_slice(&v.to_le_bytes()); }
    fn i32(&mut self, v: i32) { self.buf.extend_from_slice(&v.to_le_bytes()); }
    fn u64(&mut self, v: u64) { self.buf.extend_from_slice(&v.to_le_bytes()); }
    fn bytes(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        self.buf.extend_from_slice(b);
    }
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self { Self { buf, pos: 0 } }
    fn u8(&mut self) -> Option<u8> {
        let v = *self.buf.get(self.pos)?;
        self.pos += 1;
        Some(v)
    }
    fn bool(&mut self) -> Option<bool> { Some(self.u8()? != 0) }
    fn u16(&mut self) -> Option<u16> {
        let s = self.buf.get(self.pos..self.pos + 2)?;
        self.pos += 2;
        Some(u16::from_le_bytes([s[0], s[1]]))
    }
    fn i16(&mut self) -> Option<i16> { Some(self.u16()? as i16) }
    fn u32(&mut self) -> Option<u32> {
        let s = self.buf.get(self.pos..self.pos + 4)?;
        self.pos += 4;
        Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn i32(&mut self) -> Option<i32> { Some(self.u32()? as i32) }
    fn u64(&mut self) -> Option<u64> {
        let s = self.buf.get(self.pos..self.pos + 8)?;
        self.pos += 8;
        Some(u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
    }
    fn bytes_into(&mut self, dst: &mut [u8]) -> Option<()> {
        let len = self.u32()? as usize;
        if len != dst.len() { return None; }
        let s = self.buf.get(self.pos..self.pos + len)?;
        dst.copy_from_slice(s);
        self.pos += len;
        Some(())
    }
}

impl Gba {
    pub fn save_state(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.buf.extend_from_slice(MAGIC);

        // CPU
        for r in self.cpu.r { w.u32(r); }
        w.u32(self.cpu.cpsr);
        w.u32(self.cpu.spsr);
        for r in self.cpu.r_usr { w.u32(r); }
        for r in self.cpu.r_fiq { w.u32(r); }
        w.u32(self.cpu.sp_irq); w.u32(self.cpu.lr_irq); w.u32(self.cpu.spsr_irq);
        w.u32(self.cpu.sp_svc); w.u32(self.cpu.lr_svc); w.u32(self.cpu.spsr_svc);
        w.u32(self.cpu.sp_abt); w.u32(self.cpu.lr_abt); w.u32(self.cpu.spsr_abt);
        w.u32(self.cpu.sp_und); w.u32(self.cpu.lr_und); w.u32(self.cpu.spsr_und);
        w.u32(self.cpu.spsr_fiq);
        w.bool(self.cpu.in_intr_wait);

        // Memory RAMs & I/O
        w.bytes(&self.mem.ewram);
        w.bytes(&self.mem.iwram);
        w.bytes(&self.mem.pram);
        w.bytes(&self.mem.vram);
        w.bytes(&self.mem.oam);
        w.bytes(&self.mem.sram);
        w.u16(self.mem.ie);
        w.u16(self.mem.if_);
        w.u16(self.mem.ime);
        w.u16(self.mem.waitcnt);
        w.u8(self.mem.postflg);
        w.u16(self.mem.keycnt);
        w.bool(self.mem.halted);

        // PPU
        w.u16(self.ppu.dispcnt);
        w.u16(self.ppu.dispstat);
        w.u16(self.ppu.vcount);
        for i in 0..4 { w.u16(self.ppu.bgcnt[i]); w.u16(self.ppu.bghofs[i]); w.u16(self.ppu.bgvofs[i]); }
        for i in 0..2 {
            w.i16(self.ppu.bgpa[i]); w.i16(self.ppu.bgpb[i]);
            w.i16(self.ppu.bgpc[i]); w.i16(self.ppu.bgpd[i]);
            w.i32(self.ppu.bgx[i]); w.i32(self.ppu.bgy[i]);
            w.i32(self.ppu.bgx_int[i]); w.i32(self.ppu.bgy_int[i]);
        }
        w.u16(self.ppu.win0h); w.u16(self.ppu.win1h);
        w.u16(self.ppu.win0v); w.u16(self.ppu.win1v);
        w.u16(self.ppu.winin); w.u16(self.ppu.winout);
        w.u16(self.ppu.mosaic); w.u16(self.ppu.bldcnt);
        w.u16(self.ppu.bldalpha); w.u16(self.ppu.bldy);

        // DMA
        for i in 0..4 {
            let c = &self.dma.ch[i];
            w.u32(c.sad); w.u32(c.dad); w.u16(c.cnt_l); w.u16(c.cnt_h);
            w.u32(c.int_src); w.u32(c.int_dst); w.u32(c.int_cnt);
        }

        // Timers
        for i in 0..4 {
            let t = &self.timers.t[i];
            w.u16(t.reload); w.u16(t.counter); w.u16(t.ctrl); w.u32(t.sub_cycles);
        }

        // APU
        w.u16(self.apu.soundcnt_l);
        w.u16(self.apu.soundcnt_h);
        w.u16(self.apu.soundcnt_x);
        w.u16(self.apu.soundbias);
        w.u8(self.apu.latch_a as u8);
        w.u8(self.apu.latch_b as u8);
        w.u64(self.frame_count);

        w.buf
    }

    pub fn load_state(&mut self, data: &[u8]) -> bool {
        if data.len() < 8 || &data[0..8] != MAGIC {
            return false;
        }
        let mut r = Reader::new(&data[8..]);
        let res = (|| -> Option<()> {
            for i in 0..16 { self.cpu.r[i] = r.u32()?; }
            self.cpu.cpsr = r.u32()?;
            self.cpu.spsr = r.u32()?;
            for i in 0..7 { self.cpu.r_usr[i] = r.u32()?; }
            for i in 0..7 { self.cpu.r_fiq[i] = r.u32()?; }
            self.cpu.sp_irq = r.u32()?; self.cpu.lr_irq = r.u32()?; self.cpu.spsr_irq = r.u32()?;
            self.cpu.sp_svc = r.u32()?; self.cpu.lr_svc = r.u32()?; self.cpu.spsr_svc = r.u32()?;
            self.cpu.sp_abt = r.u32()?; self.cpu.lr_abt = r.u32()?; self.cpu.spsr_abt = r.u32()?;
            self.cpu.sp_und = r.u32()?; self.cpu.lr_und = r.u32()?; self.cpu.spsr_und = r.u32()?;
            self.cpu.spsr_fiq = r.u32()?;
            self.cpu.in_intr_wait = r.bool()?;

            r.bytes_into(&mut self.mem.ewram)?;
            r.bytes_into(&mut self.mem.iwram)?;
            r.bytes_into(&mut self.mem.pram)?;
            r.bytes_into(&mut self.mem.vram)?;
            r.bytes_into(&mut self.mem.oam)?;
            r.bytes_into(&mut self.mem.sram)?;
            self.mem.ie = r.u16()?;
            self.mem.if_ = r.u16()?;
            self.mem.ime = r.u16()?;
            self.mem.waitcnt = r.u16()?;
            self.mem.postflg = r.u8()?;
            self.mem.keycnt = r.u16()?;
            self.mem.halted = r.bool()?;

            self.ppu.dispcnt = r.u16()?;
            self.ppu.dispstat = r.u16()?;
            self.ppu.vcount = r.u16()?;
            for i in 0..4 {
                self.ppu.bgcnt[i] = r.u16()?;
                self.ppu.bghofs[i] = r.u16()?;
                self.ppu.bgvofs[i] = r.u16()?;
            }
            for i in 0..2 {
                self.ppu.bgpa[i] = r.i16()?; self.ppu.bgpb[i] = r.i16()?;
                self.ppu.bgpc[i] = r.i16()?; self.ppu.bgpd[i] = r.i16()?;
                self.ppu.bgx[i] = r.i32()?; self.ppu.bgy[i] = r.i32()?;
                self.ppu.bgx_int[i] = r.i32()?; self.ppu.bgy_int[i] = r.i32()?;
            }
            self.ppu.win0h = r.u16()?; self.ppu.win1h = r.u16()?;
            self.ppu.win0v = r.u16()?; self.ppu.win1v = r.u16()?;
            self.ppu.winin = r.u16()?; self.ppu.winout = r.u16()?;
            self.ppu.mosaic = r.u16()?; self.ppu.bldcnt = r.u16()?;
            self.ppu.bldalpha = r.u16()?; self.ppu.bldy = r.u16()?;

            for i in 0..4 {
                let c = &mut self.dma.ch[i];
                c.sad = r.u32()?; c.dad = r.u32()?; c.cnt_l = r.u16()?; c.cnt_h = r.u16()?;
                c.int_src = r.u32()?; c.int_dst = r.u32()?; c.int_cnt = r.u32()?;
            }

            for i in 0..4 {
                let t = &mut self.timers.t[i];
                t.reload = r.u16()?; t.counter = r.u16()?; t.ctrl = r.u16()?; t.sub_cycles = r.u32()?;
            }

            self.apu.soundcnt_l = r.u16()?;
            self.apu.soundcnt_h = r.u16()?;
            self.apu.soundcnt_x = r.u16()?;
            self.apu.soundbias = r.u16()?;
            self.apu.latch_a = r.u8()? as i8;
            self.apu.latch_b = r.u8()? as i8;
            self.apu.fifo_a.clear();
            self.apu.fifo_b.clear();
            self.frame_count = r.u64()?;
            Some(())
        })();
        res.is_some()
    }
}
