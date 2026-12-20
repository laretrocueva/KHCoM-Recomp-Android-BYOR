// GBA PPU (Scanline Renderer)
// Supports Modes 0-5, Affine BGs, 128 OAM Sprites (normal & affine),
// Windows (WIN0/WIN1/OBJWIN/WINOUT), Color Blending (BLDCNT/BLDALPHA/BLDY),
// and optional Widescreen 16:9 (288x160) mode for tiled BGs!

pub const GBA_WIDTH: usize = 240;
pub const GBA_HEIGHT: usize = 160;
pub const WIDE_WIDTH: usize = 288;
pub const WIDE_PAD: i32 = 24; // 24px extra on left + 24px extra on right = 288px

pub const COLOR_MODE_ORIGINAL: u8   = 0;
pub const COLOR_MODE_KH_VIBRANT: u8 = 1;
pub const COLOR_MODE_GBA_LCD: u8    = 2;

#[derive(Clone, Copy, Default)]
struct LayerPx {
    color: u16,
    prio: u8,
    layer: u8, // 0..3 = BG0..BG3, 4 = OBJ, 5 = Backdrop
    semi_trans: bool,
}

pub struct Ppu {
    pub dispcnt: u16,
    pub dispstat: u16,
    pub vcount: u16,
    pub bgcnt: [u16; 4],
    pub bghofs: [u16; 4],
    pub bgvofs: [u16; 4],

    // Affine BG2 (idx 0) & BG3 (idx 1)
    pub bgpa: [i16; 2],
    pub bgpb: [i16; 2],
    pub bgpc: [i16; 2],
    pub bgpd: [i16; 2],
    pub bgx: [i32; 2],
    pub bgy: [i32; 2],
    pub bgx_int: [i32; 2],
    pub bgy_int: [i32; 2],

    // Windows
    pub win0h: u16,
    pub win1h: u16,
    pub win0v: u16,
    pub win1v: u16,
    pub winin: u16,
    pub winout: u16,

    // Mosaic & Blending
    pub mosaic: u16,
    pub bldcnt: u16,
    pub bldalpha: u16,
    pub bldy: u16,

    // Recomp visual options
    pub widescreen: bool,
    pub wide_width: usize,       // Adaptive widescreen width (e.g. 266 for 5:3 RG DDS, 284 for 16:9 Thor)
    pub last_frame_width: usize, // Actual width rendered on the last frame (240 in bitmap/FMV modes)
    pub color_mode: u8,
    color_lut: Vec<u32>, // 32768-entry precomputed RGB555 -> RGBA8888 LUT for instant HD color grading

    // Output RGBA8888 framebuffers
    pub fb_std: Vec<u32>,  // 240 x 160
    pub fb_wide: Vec<u32>, // 288 x 160

    // Scanline scratch buffers (max 288 px)
    obj_color: [u16; WIDE_WIDTH],
    obj_prio: [u8; WIDE_WIDTH],
    obj_semi: [bool; WIDE_WIDTH],
    obj_win: [bool; WIDE_WIDTH],
    obj_valid: [bool; WIDE_WIDTH],
}

impl Ppu {
    pub fn new() -> Self {
        Self {
            dispcnt: 0x0080,
            dispstat: 0,
            vcount: 0,
            bgcnt: [0; 4],
            bghofs: [0; 4],
            bgvofs: [0; 4],
            bgpa: [0x0100; 2],
            bgpb: [0; 2],
            bgpc: [0; 2],
            bgpd: [0x0100; 2],
            bgx: [0; 2],
            bgy: [0; 2],
            bgx_int: [0; 2],
            bgy_int: [0; 2],
            win0h: 0,
            win1h: 0,
            win0v: 0,
            win1v: 0,
            winin: 0,
            winout: 0,
            mosaic: 0,
            bldcnt: 0,
            bldalpha: 0,
            bldy: 0,
            widescreen: false,
            wide_width: 266,
            last_frame_width: GBA_WIDTH,
            color_mode: COLOR_MODE_KH_VIBRANT,
            color_lut: Self::build_color_lut(COLOR_MODE_KH_VIBRANT),
            fb_std: vec![0xFF00_0000; GBA_WIDTH * GBA_HEIGHT],
            fb_wide: vec![0xFF00_0000; WIDE_WIDTH * GBA_HEIGHT],
            obj_color: [0; WIDE_WIDTH],
            obj_prio: [4; WIDE_WIDTH],
            obj_semi: [false; WIDE_WIDTH],
            obj_win: [false; WIDE_WIDTH],
            obj_valid: [false; WIDE_WIDTH],
        }
    }

    pub fn reload_affine_refs(&mut self) {
        self.bgx_int[0] = self.bgx[0];
        self.bgy_int[0] = self.bgy[0];
        self.bgx_int[1] = self.bgx[1];
        self.bgy_int[1] = self.bgy[1];
    }

    pub fn set_screen_aspect(&mut self, aspect: f32) {
        let clamped = aspect.clamp(1.5, 1.8);
        let w = ((GBA_HEIGHT as f32 * clamped).round() as usize).clamp(GBA_WIDTH, WIDE_WIDTH) & !1;
        self.wide_width = w;
    }

    pub fn set_color_mode(&mut self, mode: u8) {
        let m = mode.min(COLOR_MODE_GBA_LCD);
        if self.color_mode != m {
            self.color_mode = m;
            self.color_lut = Self::build_color_lut(m);
        }
    }

    fn build_color_lut(mode: u8) -> Vec<u32> {
        let mut lut = vec![0xFF00_0000u32; 32768];
        for c in 0..32768u32 {
            let r5 = (c & 0x1F) as f32 / 31.0;
            let g5 = ((c >> 5) & 0x1F) as f32 / 31.0;
            let b5 = ((c >> 10) & 0x1F) as f32 / 31.0;

            let (rf, gf, bf) = match mode {
                COLOR_MODE_KH_VIBRANT => {
                    // Kingdom Hearts HD Remaster OLED grading:
                    // Gentle filmic gamma + rich saturation boost + clean shadow contrast
                    let gr = r5.powf(1.06);
                    let gg = g5.powf(1.05);
                    let gb = b5.powf(1.03);
                    let luma = 0.299 * gr + 0.587 * gg + 0.114 * gb;
                    let sat = 1.18f32;
                    let sr = (luma + (gr - luma) * sat).clamp(0.0, 1.0);
                    let sg = (luma + (gg - luma) * sat).clamp(0.0, 1.0);
                    let sb = (luma + (gb - luma) * sat).clamp(0.0, 1.0);
                    (sr, sg, sb)
                }
                COLOR_MODE_GBA_LCD => {
                    // Authentic GBA AGS-001/101 color matrix
                    let lr = r5.powf(1.22);
                    let lg = g5.powf(1.22);
                    let lb = b5.powf(1.22);
                    let sr = (lr * 0.87 + lg * 0.10 + lb * 0.03).clamp(0.0, 1.0);
                    let sg = (lr * 0.05 + lg * 0.82 + lb * 0.13).clamp(0.0, 1.0);
                    let sb = (lr * 0.05 + lg * 0.12 + lb * 0.83).clamp(0.0, 1.0);
                    (sr, sg, sb)
                }
                _ => (r5, g5, b5),
            };

            let r = (rf * 255.0).round() as u32;
            let g = (gf * 255.0).round() as u32;
            let b = (bf * 255.0).round() as u32;
            lut[c as usize] = 0xFF00_0000 | (b << 16) | (g << 8) | r;
        }
        lut
    }

    #[inline]
    fn rgb555_to_rgba(&self, c: u16) -> u32 {
        self.color_lut[(c & 0x7FFF) as usize]
    }

    #[inline]
    fn read_pram16(pram: &[u8], idx: usize) -> u16 {
        let off = (idx & 0x1FF) * 2;
        u16::from_le_bytes([pram[off], pram[off + 1]])
    }

    #[inline]
    fn read_vram16(vram: &[u8], addr: usize) -> u16 {
        let off = addr & 0x1FFFE;
        let idx = if off >= 0x18000 { off - 0x8000 } else { off };
        u16::from_le_bytes([vram[idx], vram[idx + 1]])
    }

    pub fn render_scanline(&mut self, pram: &[u8], vram: &[u8], oam: &[u8]) {
        let y = self.vcount as usize;
        if y >= GBA_HEIGHT {
            return;
        }

        let mode = self.dispcnt & 7;
        // Only expand horizontal tilemap viewport when an active tiled BG uses a 512px scrolling map
        // (256px-wide menu/static maps leave columns 30..31 black, and Mode 3/4/5 bitmaps are 240px wide).
        let mut has_wide_scroll_bg = false;
        if self.widescreen && mode <= 1 && self.wide_width > GBA_WIDTH {
            let max_text_bg = if mode == 0 { 4 } else { 2 };
            for bg in 0..max_text_bg {
                if (self.dispcnt & (1 << (8 + bg))) != 0 && ((self.bgcnt[bg] >> 14) & 1) == 1 {
                    has_wide_scroll_bg = true;
                    break;
                }
            }
        }
        let wide = has_wide_scroll_bg;
        let width = if wide { self.wide_width } else { GBA_WIDTH };
        let x_offset: i32 = if wide { -(((width - GBA_WIDTH) / 2) as i32) } else { 0 };
        if y == 80 {
            self.last_frame_width = width;
        }

        // Forced blank -> white screen
        if (self.dispcnt & 0x0080) != 0 {
            if wide {
                let row = y * width;
                self.fb_wide[row..row + width].fill(0xFFFF_FFFF);
            } else {
                let row = y * GBA_WIDTH;
                self.fb_std[row..row + GBA_WIDTH].fill(0xFFFF_FFFF);
            }
            return;
        }

        let backdrop = Self::read_pram16(pram, 0);

        // Render OBJ layer for this scanline
        self.render_objs(y as i32, width, x_offset, pram, vram, oam);

        // Precompute active BGs for this mode
        let mut bg_line = [[0u16; WIDE_WIDTH]; 4];
        let mut bg_opaque = [[false; WIDE_WIDTH]; 4];

        match mode {
            0 => {
                for bg in 0..4 {
                    if (self.dispcnt & (1 << (8 + bg))) != 0 {
                        self.render_bg_text(bg, y as i32, width, x_offset, pram, vram, &mut bg_line[bg], &mut bg_opaque[bg]);
                    }
                }
            }
            1 => {
                for bg in 0..2 {
                    if (self.dispcnt & (1 << (8 + bg))) != 0 {
                        self.render_bg_text(bg, y as i32, width, x_offset, pram, vram, &mut bg_line[bg], &mut bg_opaque[bg]);
                    }
                }
                if (self.dispcnt & (1 << 10)) != 0 {
                    self.render_bg_affine(2, width, x_offset, pram, vram, &mut bg_line[2], &mut bg_opaque[2]);
                }
            }
            2 => {
                if (self.dispcnt & (1 << 10)) != 0 {
                    self.render_bg_affine(2, width, x_offset, pram, vram, &mut bg_line[2], &mut bg_opaque[2]);
                }
                if (self.dispcnt & (1 << 11)) != 0 {
                    self.render_bg_affine(3, width, x_offset, pram, vram, &mut bg_line[3], &mut bg_opaque[3]);
                }
            }
            3 => {
                if (self.dispcnt & (1 << 10)) != 0 {
                    for sx in 0..width {
                        let gx = sx as i32 + x_offset;
                        if gx >= 0 && gx < GBA_WIDTH as i32 {
                            let addr = (y * GBA_WIDTH + gx as usize) * 2;
                            bg_line[2][sx] = Self::read_vram16(vram, addr);
                            bg_opaque[2][sx] = true;
                        }
                    }
                }
            }
            4 => {
                if (self.dispcnt & (1 << 10)) != 0 {
                    let frame_off = if (self.dispcnt & 0x0010) != 0 { 0xA000 } else { 0 };
                    for sx in 0..width {
                        let gx = sx as i32 + x_offset;
                        if gx >= 0 && gx < GBA_WIDTH as i32 {
                            let idx = vram[frame_off + y * GBA_WIDTH + gx as usize] as usize;
                            if idx != 0 {
                                bg_line[2][sx] = Self::read_pram16(pram, idx);
                                bg_opaque[2][sx] = true;
                            }
                        }
                    }
                }
            }
            5 => {
                if (self.dispcnt & (1 << 10)) != 0 && y < 128 {
                    let frame_off = if (self.dispcnt & 0x0010) != 0 { 0xA000 } else { 0 };
                    for sx in 0..width {
                        let gx = sx as i32 + x_offset;
                        if gx >= 0 && gx < 160 {
                            let addr = frame_off + (y * 160 + gx as usize) * 2;
                            bg_line[2][sx] = Self::read_vram16(vram, addr);
                            bg_opaque[2][sx] = true;
                        }
                    }
                }
            }
            _ => {}
        }

        // Advance internal affine reference registers after scanline
        self.bgx_int[0] = self.bgx_int[0].wrapping_add(self.bgpb[0] as i32);
        self.bgy_int[0] = self.bgy_int[0].wrapping_add(self.bgpd[0] as i32);
        self.bgx_int[1] = self.bgx_int[1].wrapping_add(self.bgpb[1] as i32);
        self.bgy_int[1] = self.bgy_int[1].wrapping_add(self.bgpd[1] as i32);

        // Windows configuration
        let win0_en = (self.dispcnt & (1 << 13)) != 0;
        let win1_en = (self.dispcnt & (1 << 14)) != 0;
        let objwin_en = (self.dispcnt & (1 << 15)) != 0;
        let any_win = win0_en || win1_en || objwin_en;

        let win0_y = Self::in_win_range(y as u8, (self.win0v >> 8) as u8, (self.win0v & 0xFF) as u8);
        let win1_y = Self::in_win_range(y as u8, (self.win1v >> 8) as u8, (self.win1v & 0xFF) as u8);
        let win0_x1 = (self.win0h >> 8) as u8;
        let win0_x2 = (self.win0h & 0xFF) as u8;
        let win1_x1 = (self.win1h >> 8) as u8;
        let win1_x2 = (self.win1h & 0xFF) as u8;

        let bld_mode = (self.bldcnt >> 6) & 3;
        let eva = (self.bldalpha & 0x1F).min(16) as u32;
        let evb = ((self.bldalpha >> 8) & 0x1F).min(16) as u32;
        let evy = (self.bldy & 0x1F).min(16) as u32;

        let bg_prios = [
            (self.bgcnt[0] & 3) as u8,
            (self.bgcnt[1] & 3) as u8,
            (self.bgcnt[2] & 3) as u8,
            (self.bgcnt[3] & 3) as u8,
        ];

        let row_base = y * width;
        for sx in 0..width {
            let gx = sx as i32 + x_offset;
            let win_mask: u8 = if !any_win {
                0x3F
            } else {
                let gx_clamped = gx.clamp(0, 239) as u8;
                if win0_en && win0_y && Self::in_win_range(gx_clamped, win0_x1, win0_x2) {
                    (self.winin & 0x3F) as u8
                } else if win1_en && win1_y && Self::in_win_range(gx_clamped, win1_x1, win1_x2) {
                    ((self.winin >> 8) & 0x3F) as u8
                } else if objwin_en && self.obj_win[sx] {
                    ((self.winout >> 8) & 0x3F) as u8
                } else {
                    (self.winout & 0x3F) as u8
                }
            };

            let mut top = LayerPx { color: backdrop, prio: 4, layer: 5, semi_trans: false };
            let mut bot = top;

            if self.obj_valid[sx] && (win_mask & (1 << 4)) != 0 {
                // OBJ beats BG of equal priority
                bot = top;
                top = LayerPx {
                    color: self.obj_color[sx],
                    prio: self.obj_prio[sx],
                    layer: 4,
                    semi_trans: self.obj_semi[sx],
                };
            }

            let beats = |a: LayerPx, b_px: LayerPx| -> bool {
                if a.prio != b_px.prio {
                    a.prio < b_px.prio
                } else if b_px.layer == 4 {
                    false
                } else if a.layer == 4 {
                    true
                } else {
                    a.layer < b_px.layer
                }
            };

            for bg in 0..4u8 {
                let b = bg as usize;
                if bg_opaque[b][sx] && (win_mask & (1 << bg)) != 0 {
                    let cand = LayerPx {
                        color: bg_line[b][sx],
                        prio: bg_prios[b],
                        layer: bg,
                        semi_trans: false,
                    };
                    if beats(cand, top) {
                        bot = top;
                        top = cand;
                    } else if beats(cand, bot) {
                        bot = cand;
                    }
                }
            }

            let allow_bld = (win_mask & (1 << 5)) != 0;
            let top_target = (self.bldcnt & (1 << top.layer)) != 0;
            let bot_target = (self.bldcnt & (1 << (8 + bot.layer))) != 0;

            let final_c = if top.semi_trans && bot_target {
                Self::blend_alpha(top.color, bot.color, eva, evb)
            } else if allow_bld && top_target {
                match bld_mode {
                    1 if bot_target => Self::blend_alpha(top.color, bot.color, eva, evb),
                    2 => Self::blend_brighten(top.color, evy),
                    3 => Self::blend_darken(top.color, evy),
                    _ => top.color,
                }
            } else {
                top.color
            };

            let rgba = self.rgb555_to_rgba(final_c);
            if wide {
                self.fb_wide[row_base + sx] = rgba;
            } else {
                self.fb_std[row_base + sx] = rgba;
            }
        }
    }

    #[inline]
    fn in_win_range(v: u8, start: u8, end: u8) -> bool {
        if start <= end {
            v >= start && v < end
        } else {
            v >= start || v < end
        }
    }

    #[inline]
    fn blend_alpha(c1: u16, c2: u16, eva: u32, evb: u32) -> u16 {
        let r = ((((c1 & 0x1F) as u32) * eva + ((c2 & 0x1F) as u32) * evb) >> 4).min(31);
        let g = (((((c1 >> 5) & 0x1F) as u32) * eva + (((c2 >> 5) & 0x1F) as u32) * evb) >> 4).min(31);
        let b = (((((c1 >> 10) & 0x1F) as u32) * eva + (((c2 >> 10) & 0x1F) as u32) * evb) >> 4).min(31);
        (r | (g << 5) | (b << 10)) as u16
    }

    #[inline]
    fn blend_brighten(c: u16, evy: u32) -> u16 {
        let r = (c & 0x1F) as u32;
        let g = ((c >> 5) & 0x1F) as u32;
        let b = ((c >> 10) & 0x1F) as u32;
        let nr = r + (((31 - r) * evy) >> 4);
        let ng = g + (((31 - g) * evy) >> 4);
        let nb = b + (((31 - b) * evy) >> 4);
        (nr | (ng << 5) | (nb << 10)) as u16
    }

    #[inline]
    fn blend_darken(c: u16, evy: u32) -> u16 {
        let r = (c & 0x1F) as u32;
        let g = ((c >> 5) & 0x1F) as u32;
        let b = ((c >> 10) & 0x1F) as u32;
        let nr = r - ((r * evy) >> 4);
        let ng = g - ((g * evy) >> 4);
        let nb = b - ((b * evy) >> 4);
        (nr | (ng << 5) | (nb << 10)) as u16
    }

    fn render_bg_text(
        &self,
        bg: usize,
        y: i32,
        width: usize,
        x_offset: i32,
        pram: &[u8],
        vram: &[u8],
        out_c: &mut [u16; WIDE_WIDTH],
        out_op: &mut [bool; WIDE_WIDTH],
    ) {
        let cnt = self.bgcnt[bg];
        let char_base = (((cnt >> 2) & 3) as usize) * 0x4000;
        let bpp8 = (cnt & 0x80) != 0;
        let screen_base = (((cnt >> 8) & 0x1F) as usize) * 0x800;
        let size = (cnt >> 14) & 3;
        let (map_w, map_h) = match size {
            0 => (256, 256),
            1 => (512, 256),
            2 => (256, 512),
            _ => (512, 512),
        };

        let hofs = self.bghofs[bg] as i32;
        let vofs = self.bgvofs[bg] as i32;
        let py = (y + vofs).rem_euclid(map_h) as usize;
        let ty = py >> 3;
        let fine_y = py & 7;

        for sx in 0..width {
            let gx = sx as i32 + x_offset;
            // For 256px HUD/dialog layers overlaid on a 512px widescreen gameplay map,
            // don't wrap into unused columns 30..31 (240..255)
            if map_w == 256 && (gx < 0 || gx >= GBA_WIDTH as i32) {
                continue;
            }
            let px = (gx + hofs).rem_euclid(map_w) as usize;
            let tx = px >> 3;
            let fine_x = px & 7;

            let mut sb = screen_base;
            if tx >= 32 {
                sb += 0x800;
            }
            if ty >= 32 {
                sb += if map_w == 512 { 0x1000 } else { 0x800 };
            }
            let entry_addr = sb + ((ty & 31) * 32 + (tx & 31)) * 2;
            let entry = Self::read_vram16(vram, entry_addr);
            let tile_num = (entry & 0x3FF) as usize;
            let hflip = (entry & 0x400) != 0;
            let vflip = (entry & 0x800) != 0;
            let fx = if hflip { 7 - fine_x } else { fine_x };
            let fy = if vflip { 7 - fine_y } else { fine_y };

            if bpp8 {
                let addr = char_base + tile_num * 64 + fy * 8 + fx;
                if addr < 0x10000 {
                    let color_idx = vram[addr] as usize;
                    if color_idx != 0 {
                        out_c[sx] = Self::read_pram16(pram, color_idx);
                        out_op[sx] = true;
                    }
                }
            } else {
                let pal = ((entry >> 12) & 0xF) as usize;
                let addr = char_base + tile_num * 32 + fy * 4 + (fx >> 1);
                if addr < 0x10000 {
                    let byte = vram[addr];
                    let color_idx = if (fx & 1) == 0 { byte & 0xF } else { byte >> 4 } as usize;
                    if color_idx != 0 {
                        out_c[sx] = Self::read_pram16(pram, pal * 16 + color_idx);
                        out_op[sx] = true;
                    }
                }
            }
        }
    }

    fn render_bg_affine(
        &self,
        bg: usize,
        width: usize,
        x_offset: i32,
        pram: &[u8],
        vram: &[u8],
        out_c: &mut [u16; WIDE_WIDTH],
        out_op: &mut [bool; WIDE_WIDTH],
    ) {
        let aff = bg - 2;
        let cnt = self.bgcnt[bg];
        let char_base = (((cnt >> 2) & 3) as usize) * 0x4000;
        let screen_base = (((cnt >> 8) & 0x1F) as usize) * 0x800;
        let wrap = (cnt & 0x2000) != 0;
        let size_px = 128i32 << ((cnt >> 14) & 3);
        let tiles_per_row = (size_px >> 3) as usize;

        let pa = self.bgpa[aff] as i32;
        let pc = self.bgpc[aff] as i32;
        let mut cur_x = self.bgx_int[aff].wrapping_add(pa.wrapping_mul(x_offset));
        let mut cur_y = self.bgy_int[aff].wrapping_add(pc.wrapping_mul(x_offset));

        for sx in 0..width {
            let mut tx_px = cur_x >> 8;
            let mut ty_px = cur_y >> 8;
            cur_x = cur_x.wrapping_add(pa);
            cur_y = cur_y.wrapping_add(pc);

            if wrap {
                tx_px = tx_px.rem_euclid(size_px);
                ty_px = ty_px.rem_euclid(size_px);
            } else if tx_px < 0 || tx_px >= size_px || ty_px < 0 || ty_px >= size_px {
                continue;
            }

            let tx = (tx_px >> 3) as usize;
            let ty = (ty_px >> 3) as usize;
            let fx = (tx_px & 7) as usize;
            let fy = (ty_px & 7) as usize;

            let map_addr = (screen_base + ty * tiles_per_row + tx) & 0xFFFF;
            let tile_num = vram[map_addr] as usize;
            let pixel_addr = char_base + tile_num * 64 + fy * 8 + fx;
            if pixel_addr < 0x10000 {
                let color_idx = vram[pixel_addr] as usize;
                if color_idx != 0 {
                    out_c[sx] = Self::read_pram16(pram, color_idx);
                    out_op[sx] = true;
                }
            }
        }
    }

    fn render_objs(&mut self, y: i32, width: usize, x_offset: i32, pram: &[u8], vram: &[u8], oam: &[u8]) {
        self.obj_valid[..width].fill(false);
        self.obj_win[..width].fill(false);
        self.obj_prio[..width].fill(4);
        self.obj_semi[..width].fill(false);

        if (self.dispcnt & (1 << 12)) == 0 {
            return;
        }

        let mapping_1d = (self.dispcnt & 0x0040) != 0;
        let bitmap_mode = (self.dispcnt & 7) >= 3;

        for i in 0..128 {
            let base = i * 8;
            let attr0 = u16::from_le_bytes([oam[base], oam[base + 1]]);
            let attr1 = u16::from_le_bytes([oam[base + 2], oam[base + 3]]);
            let attr2 = u16::from_le_bytes([oam[base + 4], oam[base + 5]]);

            let obj_mode = (attr0 >> 8) & 3;
            if obj_mode == 2 {
                continue; // Disabled
            }
            let affine = (obj_mode & 1) != 0;
            let double_size = obj_mode == 3;
            let gfx_mode = (attr0 >> 10) & 3;
            let bpp8 = (attr0 & 0x2000) != 0;
            let shape = (attr0 >> 14) & 3;
            let size = (attr1 >> 14) & 3;

            let (w, h): (i32, i32) = match (shape, size) {
                (0, 0) => (8, 8),
                (0, 1) => (16, 16),
                (0, 2) => (32, 32),
                (0, 3) => (64, 64),
                (1, 0) => (16, 8),
                (1, 1) => (32, 8),
                (1, 2) => (32, 16),
                (1, 3) => (64, 32),
                (2, 0) => (8, 16),
                (2, 1) => (8, 32),
                (2, 2) => (16, 32),
                (2, 3) => (32, 64),
                _ => continue,
            };

            let mut obj_y = (attr0 & 0xFF) as i32;
            if obj_y >= 160 {
                obj_y -= 256;
            }
            let bound_h = if double_size { h * 2 } else { h };
            if y < obj_y || y >= obj_y + bound_h {
                continue;
            }

            let mut obj_x = (attr1 & 0x1FF) as i32;
            if obj_x >= 240 {
                obj_x -= 512;
            }
            let bound_w = if double_size { w * 2 } else { w };

            let base_tile = (attr2 & 0x3FF) as usize;
            if bitmap_mode && base_tile < 512 {
                continue;
            }
            let prio = ((attr2 >> 10) & 3) as u8;
            let pal = ((attr2 >> 12) & 0xF) as usize;

            let (pa, pb, pc, pd) = if affine {
                let p_idx = ((attr1 >> 9) & 0x1F) as usize;
                let p_base = p_idx * 32;
                let a = i16::from_le_bytes([oam[p_base + 6], oam[p_base + 7]]) as i32;
                let b = i16::from_le_bytes([oam[p_base + 14], oam[p_base + 15]]) as i32;
                let c = i16::from_le_bytes([oam[p_base + 22], oam[p_base + 23]]) as i32;
                let d = i16::from_le_bytes([oam[p_base + 30], oam[p_base + 31]]) as i32;
                (a, b, c, d)
            } else {
                (256, 0, 0, 256)
            };

            let hflip = !affine && (attr1 & 0x1000) != 0;
            let vflip = !affine && (attr1 & 0x2000) != 0;

            let local_y = y - obj_y;
            let half_w = bound_w >> 1;
            let half_h = bound_h >> 1;

            for lx in 0..bound_w {
                let screen_x = obj_x + lx - x_offset;
                if screen_x < 0 || screen_x >= width as i32 {
                    continue;
                }
                let sx = screen_x as usize;

                let (tex_x, tex_y) = if affine {
                    let dx = lx - half_w;
                    let dy = local_y - half_h;
                    let tx = ((pa * dx + pb * dy) >> 8) + (w >> 1);
                    let ty = ((pc * dx + pd * dy) >> 8) + (h >> 1);
                    (tx, ty)
                } else {
                    let tx = if hflip { w - 1 - lx } else { lx };
                    let ty = if vflip { h - 1 - local_y } else { local_y };
                    (tx, ty)
                };

                if tex_x < 0 || tex_x >= w || tex_y < 0 || tex_y >= h {
                    continue;
                }

                let tile_x = (tex_x >> 3) as usize;
                let tile_y = (tex_y >> 3) as usize;
                let fx = (tex_x & 7) as usize;
                let fy = (tex_y & 7) as usize;

                let color_idx = if bpp8 {
                    let tile = if mapping_1d {
                        (base_tile + tile_y * ((w >> 3) as usize) * 2 + tile_x * 2) & 0x3FF
                    } else {
                        ((base_tile & !1) + tile_y * 32 + tile_x * 2) & 0x3FF
                    };
                    let addr = 0x10000 + tile * 32 + fy * 8 + fx;
                    if addr < 0x18000 { vram[addr] as usize } else { 0 }
                } else {
                    let tile = if mapping_1d {
                        (base_tile + tile_y * ((w >> 3) as usize) + tile_x) & 0x3FF
                    } else {
                        (base_tile + tile_y * 32 + tile_x) & 0x3FF
                    };
                    let addr = 0x10000 + tile * 32 + fy * 4 + (fx >> 1);
                    if addr < 0x18000 {
                        let byte = vram[addr];
                        if (fx & 1) == 0 { (byte & 0xF) as usize } else { (byte >> 4) as usize }
                    } else {
                        0
                    }
                };

                if color_idx == 0 {
                    continue;
                }

                if gfx_mode == 2 {
                    self.obj_win[sx] = true;
                } else if !self.obj_valid[sx] || prio < self.obj_prio[sx] {
                    self.obj_valid[sx] = true;
                    self.obj_prio[sx] = prio;
                    self.obj_semi[sx] = gfx_mode == 1;
                    self.obj_color[sx] = if bpp8 {
                        Self::read_pram16(pram, 256 + color_idx)
                    } else {
                        Self::read_pram16(pram, 256 + pal * 16 + color_idx)
                    };
                }
            }
        }
    }
}
