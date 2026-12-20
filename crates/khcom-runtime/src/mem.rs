// GBA Memory Map & Bus
// Supports BIOS HLE stub, EWRAM (256KB), IWRAM (32KB), I/O, Palette (1KB),
// VRAM (96KB), OAM (1KB), 32MB ROM (KH:CoM B8CP), and 32KB SRAM/FRAM (SRAM_F_V103).

pub const EWRAM_SIZE: usize = 256 * 1024;
pub const IWRAM_SIZE: usize = 32 * 1024;
pub const PRAM_SIZE: usize = 1024;
pub const VRAM_SIZE: usize = 96 * 1024;
pub const OAM_SIZE: usize = 1024;
pub const SRAM_SIZE: usize = 32 * 1024;
pub const BIOS_SIZE: usize = 16 * 1024;

pub const IRQ_VBLANK: u16 = 1 << 0;
pub const IRQ_HBLANK: u16 = 1 << 1;
pub const IRQ_VCOUNT: u16 = 1 << 2;
pub const IRQ_TIMER0: u16 = 1 << 3;
pub const IRQ_TIMER1: u16 = 1 << 4;
pub const IRQ_TIMER2: u16 = 1 << 5;
pub const IRQ_TIMER3: u16 = 1 << 6;
pub const IRQ_SERIAL: u16 = 1 << 7;
pub const IRQ_DMA0: u16 = 1 << 8;
pub const IRQ_DMA1: u16 = 1 << 9;
pub const IRQ_DMA2: u16 = 1 << 10;
pub const IRQ_DMA3: u16 = 1 << 11;
pub const IRQ_KEYPAD: u16 = 1 << 12;
pub const IRQ_GAMEPAK: u16 = 1 << 13;

pub struct Memory {
    pub bios: Vec<u8>,
    pub ewram: Vec<u8>,
    pub iwram: Vec<u8>,
    pub pram: Vec<u8>,
    pub vram: Vec<u8>,
    pub oam: Vec<u8>,
    pub rom: Vec<u8>,
    pub sram: Vec<u8>,
    pub sram_dirty: bool,
    pub bios_latch: u32,

    // Interrupt & System Control I/O
    pub ie: u16,
    pub if_: u16,
    pub ime: u16,
    pub waitcnt: u16,
    pub postflg: u8,
    pub keyinput: u16,
    pub keycnt: u16,
    pub rcnt: u16,
    pub siocnt: u16,
    pub halted: bool,
}

impl Memory {
    pub fn new(rom: Vec<u8>) -> Self {
        let mut bios = vec![0u8; BIOS_SIZE];
        Self::init_hle_bios(&mut bios);
        Self {
            bios,
            ewram: vec![0u8; EWRAM_SIZE],
            iwram: vec![0u8; IWRAM_SIZE],
            pram: vec![0u8; PRAM_SIZE],
            vram: vec![0u8; VRAM_SIZE],
            oam: vec![0u8; OAM_SIZE],
            rom,
            sram: vec![0xFFu8; SRAM_SIZE],
            sram_dirty: false,
            bios_latch: 0xE129_F000,
            ie: 0,
            if_: 0,
            ime: 0,
            waitcnt: 0,
            postflg: 1,
            keyinput: 0x03FF,
            keycnt: 0,
            rcnt: 0,
            siocnt: 0,
            halted: false,
        }
    }

    fn init_hle_bios(bios: &mut [u8]) {
        // Place standard GBA IRQ vector trampoline at 0x00000018 -> 0x00000128
        // 0x00000018: B 0x00000128  => offset = (0x128 - 0x20) / 4 = 0x42 => 0xEA000042
        Self::write_u32_slice(bios, 0x0018, 0xEA00_0042);

        // 0x00000128: Standard GBA BIOS IRQ handler
        // STMFD sp!, {r0-r3, r12, lr}
        Self::write_u32_slice(bios, 0x0128, 0xE92D_500F);
        // MOV r0, #0x04000000
        Self::write_u32_slice(bios, 0x012C, 0xE3A0_0301);
        // ADD lr, pc, #0   (lr = 0x00000138)
        Self::write_u32_slice(bios, 0x0130, 0xE28F_E000);
        // LDR pc, [r0, #-4]  (reads [0x03FFFFFC] -> mirrors IWRAM [0x03007FFC])
        Self::write_u32_slice(bios, 0x0134, 0xE510_F004);
        // LDMFD sp!, {r0-r3, r12, lr}
        Self::write_u32_slice(bios, 0x0138, 0xE8BD_500F);
        // SUBS pc, lr, #4
        Self::write_u32_slice(bios, 0x013C, 0xE25E_F004);
    }

    fn write_u32_slice(buf: &mut [u8], addr: usize, val: u32) {
        buf[addr..addr + 4].copy_from_slice(&val.to_le_bytes());
    }

    #[inline]
    pub fn request_irq(&mut self, flag: u16) {
        self.if_ |= flag;
        if (self.ie & self.if_) != 0 {
            self.halted = false;
        }
    }

    #[inline]
    pub fn irq_pending(&self) -> bool {
        (self.ime & 1) != 0 && (self.ie & self.if_) != 0
    }

    #[inline]
    pub fn vram_index(addr: u32) -> usize {
        let off = (addr & 0x1FFFF) as usize;
        if off >= 0x18000 {
            off - 0x8000
        } else {
            off
        }
    }

    #[inline]
    pub fn read8_plain(&self, addr: u32) -> u8 {
        match addr >> 24 {
            0x00 => {
                if (addr as usize) < BIOS_SIZE {
                    self.bios[addr as usize]
                } else {
                    0
                }
            }
            0x02 => self.ewram[(addr as usize) & (EWRAM_SIZE - 1)],
            0x03 => self.iwram[(addr as usize) & (IWRAM_SIZE - 1)],
            0x05 => self.pram[(addr as usize) & (PRAM_SIZE - 1)],
            0x06 => self.vram[Self::vram_index(addr)],
            0x07 => self.oam[(addr as usize) & (OAM_SIZE - 1)],
            0x08..=0x0D => {
                let off = (addr & 0x01FF_FFFF) as usize;
                if off < self.rom.len() {
                    self.rom[off]
                } else {
                    // GBA open-bus ROM out-of-bounds: (addr/2) & 0xFFFF
                    let hw = ((addr >> 1) & 0xFFFF) as u16;
                    if (addr & 1) == 0 {
                        (hw & 0xFF) as u8
                    } else {
                        (hw >> 8) as u8
                    }
                }
            }
            0x0E | 0x0F => self.sram[(addr as usize) & (SRAM_SIZE - 1)],
            _ => 0,
        }
    }

    #[inline]
    pub fn read16_plain(&self, addr: u32) -> u16 {
        let a = addr & !1;
        match a >> 24 {
            0x00 => {
                let off = a as usize;
                if off + 1 < BIOS_SIZE {
                    u16::from_le_bytes([self.bios[off], self.bios[off + 1]])
                } else {
                    0
                }
            }
            0x02 => {
                let off = (a as usize) & (EWRAM_SIZE - 1);
                u16::from_le_bytes([self.ewram[off], self.ewram[off + 1]])
            }
            0x03 => {
                let off = (a as usize) & (IWRAM_SIZE - 1);
                u16::from_le_bytes([self.iwram[off], self.iwram[off + 1]])
            }
            0x05 => {
                let off = (a as usize) & (PRAM_SIZE - 1);
                u16::from_le_bytes([self.pram[off], self.pram[off + 1]])
            }
            0x06 => {
                let off = Self::vram_index(a);
                u16::from_le_bytes([self.vram[off], self.vram[off + 1]])
            }
            0x07 => {
                let off = (a as usize) & (OAM_SIZE - 1);
                u16::from_le_bytes([self.oam[off], self.oam[off + 1]])
            }
            0x08..=0x0D => {
                let off = (a & 0x01FF_FFFF) as usize;
                if off + 1 < self.rom.len() {
                    u16::from_le_bytes([self.rom[off], self.rom[off + 1]])
                } else {
                    ((a >> 1) & 0xFFFF) as u16
                }
            }
            0x0E | 0x0F => {
                let b = self.sram[(addr as usize) & (SRAM_SIZE - 1)] as u16;
                b | (b << 8)
            }
            _ => 0,
        }
    }

    #[inline]
    pub fn read32_plain(&self, addr: u32) -> u32 {
        let a = addr & !3;
        match a >> 24 {
            0x00 => {
                let off = a as usize;
                if off + 3 < BIOS_SIZE {
                    u32::from_le_bytes([
                        self.bios[off],
                        self.bios[off + 1],
                        self.bios[off + 2],
                        self.bios[off + 3],
                    ])
                } else {
                    0
                }
            }
            0x02 => {
                let off = (a as usize) & (EWRAM_SIZE - 1);
                u32::from_le_bytes([
                    self.ewram[off],
                    self.ewram[off + 1],
                    self.ewram[off + 2],
                    self.ewram[off + 3],
                ])
            }
            0x03 => {
                let off = (a as usize) & (IWRAM_SIZE - 1);
                u32::from_le_bytes([
                    self.iwram[off],
                    self.iwram[off + 1],
                    self.iwram[off + 2],
                    self.iwram[off + 3],
                ])
            }
            0x05 => {
                let off = (a as usize) & (PRAM_SIZE - 1);
                u32::from_le_bytes([
                    self.pram[off],
                    self.pram[off + 1],
                    self.pram[off + 2],
                    self.pram[off + 3],
                ])
            }
            0x06 => {
                let off = Self::vram_index(a);
                u32::from_le_bytes([
                    self.vram[off],
                    self.vram[off + 1],
                    self.vram[off + 2],
                    self.vram[off + 3],
                ])
            }
            0x07 => {
                let off = (a as usize) & (OAM_SIZE - 1);
                u32::from_le_bytes([
                    self.oam[off],
                    self.oam[off + 1],
                    self.oam[off + 2],
                    self.oam[off + 3],
                ])
            }
            0x08..=0x0D => {
                let off = (a & 0x01FF_FFFF) as usize;
                if off + 3 < self.rom.len() {
                    u32::from_le_bytes([
                        self.rom[off],
                        self.rom[off + 1],
                        self.rom[off + 2],
                        self.rom[off + 3],
                    ])
                } else {
                    let lo = ((a >> 1) & 0xFFFF) as u32;
                    let hi = (((a + 2) >> 1) & 0xFFFF) as u32;
                    lo | (hi << 16)
                }
            }
            0x0E | 0x0F => {
                let b = self.sram[(addr as usize) & (SRAM_SIZE - 1)] as u32;
                b * 0x0101_0101
            }
            _ => 0,
        }
    }

    #[inline]
    pub fn write8_plain(&mut self, addr: u32, val: u8) {
        match addr >> 24 {
            0x02 => self.ewram[(addr as usize) & (EWRAM_SIZE - 1)] = val,
            0x03 => self.iwram[(addr as usize) & (IWRAM_SIZE - 1)] = val,
            0x05 => {
                // 8-bit writes to PRAM write duplicated 16-bit halfword
                let off = (addr as usize) & (PRAM_SIZE - 2);
                self.pram[off] = val;
                self.pram[off + 1] = val;
            }
            0x06 => {
                // 8-bit writes to BG VRAM write duplicated 16-bit halfword; OBJ VRAM ignores 8-bit
                let off = Self::vram_index(addr) & !1;
                if off < 0x10000 {
                    self.vram[off] = val;
                    self.vram[off + 1] = val;
                }
            }
            0x07 => {
                // 8-bit writes to OAM are ignored on GBA
            }
            0x0E | 0x0F => {
                let off = (addr as usize) & (SRAM_SIZE - 1);
                if self.sram[off] != val {
                    self.sram[off] = val;
                    self.sram_dirty = true;
                }
            }
            _ => {}
        }
    }

    #[inline]
    pub fn write16_plain(&mut self, addr: u32, val: u16) {
        let a = addr & !1;
        let bytes = val.to_le_bytes();
        match a >> 24 {
            0x02 => {
                let off = (a as usize) & (EWRAM_SIZE - 1);
                self.ewram[off] = bytes[0];
                self.ewram[off + 1] = bytes[1];
            }
            0x03 => {
                let off = (a as usize) & (IWRAM_SIZE - 1);
                self.iwram[off] = bytes[0];
                self.iwram[off + 1] = bytes[1];
            }
            0x05 => {
                let off = (a as usize) & (PRAM_SIZE - 1);
                self.pram[off] = bytes[0];
                self.pram[off + 1] = bytes[1];
            }
            0x06 => {
                let off = Self::vram_index(a);
                self.vram[off] = bytes[0];
                self.vram[off + 1] = bytes[1];
            }
            0x07 => {
                let off = (a as usize) & (OAM_SIZE - 1);
                self.oam[off] = bytes[0];
                self.oam[off + 1] = bytes[1];
            }
            0x0E | 0x0F => {
                let off = (addr as usize) & (SRAM_SIZE - 1);
                let b = ((val >> ((addr & 1) * 8)) & 0xFF) as u8;
                if self.sram[off] != b {
                    self.sram[off] = b;
                    self.sram_dirty = true;
                }
            }
            _ => {}
        }
    }

    #[inline]
    pub fn write32_plain(&mut self, addr: u32, val: u32) {
        let a = addr & !3;
        let bytes = val.to_le_bytes();
        match a >> 24 {
            0x02 => {
                let off = (a as usize) & (EWRAM_SIZE - 1);
                self.ewram[off..off + 4].copy_from_slice(&bytes);
            }
            0x03 => {
                let off = (a as usize) & (IWRAM_SIZE - 1);
                self.iwram[off..off + 4].copy_from_slice(&bytes);
            }
            0x05 => {
                let off = (a as usize) & (PRAM_SIZE - 1);
                self.pram[off..off + 4].copy_from_slice(&bytes);
            }
            0x06 => {
                let off = Self::vram_index(a);
                self.vram[off..off + 4].copy_from_slice(&bytes);
            }
            0x07 => {
                let off = (a as usize) & (OAM_SIZE - 1);
                self.oam[off..off + 4].copy_from_slice(&bytes);
            }
            0x0E | 0x0F => {
                let off = (addr as usize) & (SRAM_SIZE - 1);
                let b = ((val >> ((addr & 3) * 8)) & 0xFF) as u8;
                if self.sram[off] != b {
                    self.sram[off] = b;
                    self.sram_dirty = true;
                }
            }
            _ => {}
        }
    }
}
