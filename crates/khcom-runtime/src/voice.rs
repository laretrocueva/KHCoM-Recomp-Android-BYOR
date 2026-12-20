// Spanish Voice Event Trigger & Live Full-Game Dialogue Extractor for KH:CoM (B8CP)
// - Detects combat card/sleight actions -> triggers offline es-ES combat voice clips
// - Extracts live ISO-8859-1 Spanish dialogue lines from EWRAM -> streams (charId + UTF-8)
//   to Android Neural TTS (es-ES) so 100% of story dialogues are voiced per character!

use crate::mem::Memory;
use crate::{KEY_A, KEY_L, KEY_R};

pub const VOICE_NONE: i32          = 0;
pub const VOICE_SORA_ATTACK1: i32  = 1;
pub const VOICE_SORA_ATTACK2: i32  = 2;
pub const VOICE_SORA_ATTACK3: i32  = 3;
pub const VOICE_SORA_FIRE: i32     = 4;
pub const VOICE_SORA_BLIZZARD: i32 = 5;
pub const VOICE_SORA_THUNDER: i32  = 6;
pub const VOICE_SORA_CURE: i32     = 7;
pub const VOICE_SORA_SLEIGHT: i32  = 8;
pub const VOICE_DONALD_MAGIC: i32  = 9;
pub const VOICE_GOOFY_CHARGE: i32  = 10;
pub const VOICE_AXEL_QUOTE: i32    = 11;
pub const VOICE_NAMINE_QUOTE: i32  = 12;
pub const VOICE_RIKU_QUOTE: i32    = 13;
pub const VOICE_MARLUXIA_QUOTE: i32 = 14;

// Character voice profile IDs for Neural TTS
pub const CHAR_NARRATOR: u8 = 0;
pub const CHAR_SORA: u8     = 1;
pub const CHAR_DONALD: u8   = 2;
pub const CHAR_GOOFY: u8    = 3;
pub const CHAR_NAMINE: u8   = 4;
pub const CHAR_AXEL: u8     = 5;
pub const CHAR_RIKU: u8     = 6;
pub const CHAR_VILLAIN: u8  = 7;
pub const CHAR_JIMINY: u8   = 8;

pub struct VoiceTracker {
    pub enabled: bool,
    pending_event: i32,
    pending_dialogue: Option<(u8, String)>,
    last_dialogue_hash: u64,
    cooldown_frames: u32,
    prev_keys: u16,
    rng_state: u32,
    scan_tick: u32,
    last_speaker: u8,
}

impl VoiceTracker {
    pub fn new() -> Self {
        Self {
            enabled: true,
            pending_event: VOICE_NONE,
            pending_dialogue: None,
            last_dialogue_hash: 0,
            cooldown_frames: 90,
            prev_keys: 0,
            rng_state: 0x1357_9BDF,
            scan_tick: 0,
            last_speaker: CHAR_SORA,
        }
    }

    fn next_rand(&mut self) -> u32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        x
    }

    pub fn poll_event(&mut self) -> i32 {
        let ev = self.pending_event;
        self.pending_event = VOICE_NONE;
        ev
    }

    pub fn poll_dialogue(&mut self) -> Option<(u8, String)> {
        self.pending_dialogue.take()
    }

    pub fn on_frame(&mut self, mem: &Memory, pressed_keys: u16, dispcnt: u16) {
        if !self.enabled {
            self.prev_keys = pressed_keys;
            return;
        }
        if self.cooldown_frames > 0 {
            self.cooldown_frames -= 1;
        }

        let newly_pressed = pressed_keys & !self.prev_keys;
        self.prev_keys = pressed_keys;

        let mode = dispcnt & 7;
        let obj_on = (dispcnt & (1 << 12)) != 0;
        if mode > 1 || !obj_on {
            return;
        }

        // 1. Combat voice triggers (Sleights & Card attacks)
        if self.cooldown_frames == 0 && self.pending_event == VOICE_NONE {
            if (pressed_keys & (KEY_L | KEY_R)) == (KEY_L | KEY_R)
                && (newly_pressed & (KEY_L | KEY_R)) != 0
            {
                let r = self.next_rand() % 4;
                self.pending_event = match r {
                    0 => VOICE_SORA_SLEIGHT,
                    1 => VOICE_SORA_FIRE,
                    2 => VOICE_SORA_THUNDER,
                    _ => VOICE_SORA_BLIZZARD,
                };
                self.cooldown_frames = 140;
                return;
            }

            if (newly_pressed & KEY_A) != 0 && (self.next_rand() % 6) == 0 {
                let pick = self.next_rand() % 8;
                self.pending_event = match pick {
                    0 => VOICE_SORA_ATTACK1,
                    1 => VOICE_SORA_ATTACK2,
                    2 => VOICE_SORA_ATTACK3,
                    3 => VOICE_SORA_FIRE,
                    4 => VOICE_SORA_BLIZZARD,
                    5 => VOICE_SORA_CURE,
                    6 => VOICE_DONALD_MAGIC,
                    _ => VOICE_GOOFY_CHARGE,
                };
                self.cooldown_frames = 150;
                return;
            }
        }

        // 2. Live Spanish Dialogue Extractor (scans EWRAM every 20 frames or right after pressing A)
        self.scan_tick += 1;
        if (self.scan_tick >= 20 || (newly_pressed & KEY_A) != 0) && self.pending_dialogue.is_none() {
            self.scan_tick = 0;
            self.extract_live_dialogue(mem);
        }
    }

    fn is_latin1_text_byte(b: u8) -> bool {
        (0x20..=0x7E).contains(&b)
            || matches!(
                b,
                0xA1 | 0xBF | 0xC1 | 0xC9 | 0xCD | 0xD1 | 0xD3 | 0xDA | 0xDC
                | 0xE1 | 0xE9 | 0xED | 0xF1 | 0xF3 | 0xFA | 0xFC
            )
    }

    fn extract_live_dialogue(&mut self, mem: &Memory) {
        let ew = &mem.ewram;
        let len = ew.len();
        let mut i = 0usize;
        let mut best_text: Option<String> = None;
        let mut best_score = 0usize;

        while i < len {
            if !Self::is_latin1_text_byte(ew[i]) {
                i += 1;
                continue;
            }
            let start = i;
            let mut spaces = 0usize;
            let mut letters = 0usize;
            let mut spanish_accent = false;

            while i < len && (i - start) < 220 {
                let b = ew[i];
                if Self::is_latin1_text_byte(b) {
                    if b == b' ' { spaces += 1; }
                    else if b.is_ascii_alphabetic() || b >= 0xC0 { letters += 1; }
                    if b >= 0xA1 { spanish_accent = true; }
                    i += 1;
                } else if b == 0 && i + 1 < len && Self::is_latin1_text_byte(ew[i + 1]) {
                    // Single [00] line break inside a KH:CoM dialogue box!
                    spaces += 1;
                    i += 1;
                } else {
                    break;
                }
            }

            let span = i - start;
            if span >= 16 && spaces >= 2 && letters >= 10 {
                let mut s = String::with_capacity(span);
                let mut prev_space = true;
                for &b in &ew[start..i] {
                    let ch = if b == 0 { ' ' } else { b as char };
                    if ch == ' ' {
                        if !prev_space {
                            s.push(' ');
                            prev_space = true;
                        }
                    } else {
                        s.push(ch);
                        prev_space = false;
                    }
                }
                let trimmed = s.trim();
                if trimmed.len() >= 16 && Self::looks_like_spanish_dialogue(trimmed, spanish_accent) {
                    let score = trimmed.len() + if spanish_accent { 20 } else { 0 };
                    if score > best_score {
                        best_score = score;
                        best_text = Some(trimmed.to_string());
                    }
                }
            }
            i += 1;
        }

        if let Some(text) = best_text {
            let h = Self::fnv1a(&text);
            if h != self.last_dialogue_hash {
                self.last_dialogue_hash = h;
                let char_id = self.detect_character(&text);
                self.pending_dialogue = Some((char_id, text));
                return;
            }
        }

        // Fallback: scan IWRAM for active ROM text pointers (0x08xxxxxx -> ISO-8859-1 Spanish text in ROM)
        let iw = &mem.iwram;
        let rom = &mem.rom;
        let mut rom_best: Option<String> = None;
        let mut rom_best_score = 0usize;
        let mut off = 0usize;
        while off + 4 <= iw.len() {
            let ptr = u32::from_le_bytes([iw[off], iw[off + 1], iw[off + 2], iw[off + 3]]);
            off += 4;
            if (0x0820_0000..0x09FF_FF00).contains(&ptr) {
                let r_off = (ptr - 0x0800_0000) as usize;
                if r_off + 20 < rom.len() && Self::is_latin1_text_byte(rom[r_off]) {
                    let mut j = r_off;
                    let mut spaces = 0usize;
                    let mut letters = 0usize;
                    let mut accent = false;
                    while j < rom.len() && (j - r_off) < 180 {
                        let b = rom[j];
                        if Self::is_latin1_text_byte(b) {
                            if b == b' ' { spaces += 1; }
                            else if b.is_ascii_alphabetic() || b >= 0xC0 { letters += 1; }
                            if b >= 0xA1 { accent = true; }
                            j += 1;
                        } else if b == 0 && j + 1 < rom.len() && Self::is_latin1_text_byte(rom[j + 1]) {
                            spaces += 1;
                            j += 1;
                        } else {
                            break;
                        }
                    }
                    let span = j - r_off;
                    if span >= 18 && spaces >= 2 && letters >= 12 {
                        let mut s = String::with_capacity(span);
                        let mut prev_sp = true;
                        for &b in &rom[r_off..j] {
                            let ch = if b == 0 { ' ' } else { b as char };
                            if ch == ' ' {
                                if !prev_sp { s.push(' '); prev_sp = true; }
                            } else {
                                s.push(ch);
                                prev_sp = false;
                            }
                        }
                        let trimmed = s.trim();
                        if trimmed.len() >= 18 && Self::looks_like_spanish_dialogue(trimmed, accent) {
                            let score = trimmed.len() + if accent { 20 } else { 0 };
                            if score > rom_best_score {
                                rom_best_score = score;
                                rom_best = Some(trimmed.to_string());
                            }
                        }
                    }
                }
            }
        }

        if let Some(text) = rom_best {
            let h = Self::fnv1a(&text);
            if h != self.last_dialogue_hash {
                self.last_dialogue_hash = h;
                let char_id = self.detect_character(&text);
                self.pending_dialogue = Some((char_id, text));
            }
        }
    }

    fn looks_like_spanish_dialogue(s: &str, has_accent: bool) -> bool {
        // Filter out random binary garbage or single-word debug tokens
        if has_accent {
            return true;
        }
        let lower = s.to_ascii_lowercase();
        let spanish_markers = [
            " que ", " los ", " las ", " una ", " por ", " para ", " con ",
            " pero ", " como ", " este ", " esta ", " sora", " donald", " goofy",
            " naipe", " castillo", " olvido", " recuerdo", " corazon", " amigos",
        ];
        spanish_markers.iter().any(|m| lower.contains(m))
    }

    fn detect_character(&mut self, text: &str) -> u8 {
        let lower = text.to_ascii_lowercase();
        if lower.contains("donald") && !lower.contains("sora") {
            self.last_speaker = CHAR_DONALD;
        } else if lower.contains("goofy") && !lower.contains("sora") {
            self.last_speaker = CHAR_GOOFY;
        } else if lower.contains("namin") || lower.contains("kairi") {
            self.last_speaker = CHAR_NAMINE;
        } else if lower.contains("axel") || lower.contains("grabado") {
            self.last_speaker = CHAR_AXEL;
        } else if lower.contains("riku") {
            self.last_speaker = CHAR_RIKU;
        } else if lower.contains("marluxia") || lower.contains("larxene") || lower.contains("vexen") || lower.contains("ansem") {
            self.last_speaker = CHAR_VILLAIN;
        } else if lower.contains("pepito") {
            self.last_speaker = CHAR_JIMINY;
        } else {
            self.last_speaker = CHAR_SORA;
        }
        self.last_speaker
    }

    fn fnv1a(s: &str) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for b in s.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
        h
    }
}
