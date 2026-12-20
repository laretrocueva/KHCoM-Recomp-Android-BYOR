// khcom-recomp: Static ARM7TDMI -> Native Rust Recompiler for Kingdom Hearts: Chain of Memories (B8CP)
//
// Analyzes the 32 MB GBA ROM, discovers reachable Thumb & ARM functions (entry point, BL targets,
// function prologues), lifts straight-line & intra-function control flow into native Rust functions,
// and emits crates/khcom-runtime/src/generated.rs.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::PathBuf;

const ROM_BASE: u32 = 0x0800_0000;
const MAX_FUNCS: usize = 600;
const MAX_INSTRS_PER_FUNC: usize = 96;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum IsaMode {
    Arm,
    Thumb,
}

fn read_u16(rom: &[u8], addr: u32) -> Option<u16> {
    if addr < ROM_BASE { return None; }
    let off = (addr - ROM_BASE) as usize;
    if off + 1 >= rom.len() { return None; }
    Some(u16::from_le_bytes([rom[off], rom[off + 1]]))
}

fn read_u32(rom: &[u8], addr: u32) -> Option<u32> {
    if addr < ROM_BASE { return None; }
    let off = (addr - ROM_BASE) as usize;
    if off + 3 >= rom.len() { return None; }
    Some(u32::from_le_bytes([rom[off], rom[off + 1], rom[off + 2], rom[off + 3]]))
}

fn discover_functions(rom: &[u8]) -> BTreeMap<u32, IsaMode> {
    let mut funcs: BTreeMap<u32, IsaMode> = BTreeMap::new();
    let mut queue: VecDeque<(u32, IsaMode)> = VecDeque::new();

    // 1. Entry point at 0x08000000 -> follow initial branch
    if let Some(w0) = read_u32(rom, ROM_BASE) {
        if (w0 & 0x0E00_0000) == 0x0A00_0000 {
            let mut off = (w0 & 0x00FF_FFFF) as i32;
            if (off & 0x0080_0000) != 0 { off |= !0x00FF_FFFF; }
            let target = ROM_BASE.wrapping_add(8).wrapping_add((off << 2) as u32);
            queue.push_back((target, IsaMode::Arm));
        }
    }

    // 2. Scan first 512 KB of ROM for Thumb BL pairs and Thumb PUSH {..., lr} prologues
    let scan_end = (rom.len().min(512 * 1024)) as u32;
    let mut off = 0xC0u32;
    while off + 4 <= scan_end {
        let addr = ROM_BASE + off;
        let hw1 = read_u16(rom, addr).unwrap();
        let hw2 = read_u16(rom, addr + 2).unwrap();
        // Thumb BL (prefix 0xF000..0xF7FF, suffix 0xF800..0xFFFF)
        if (hw1 & 0xF800) == 0xF000 && (hw2 & 0xF800) == 0xF800 {
            let mut hi = (hw1 & 0x7FF) as i32;
            if (hi & 0x400) != 0 { hi |= !0x7FF; }
            let lo = ((hw2 & 0x7FF) as u32) << 1;
            let target = addr.wrapping_add(4).wrapping_add((hi << 12) as u32).wrapping_add(lo);
            if target >= ROM_BASE + 0xC0 && target < ROM_BASE + (rom.len() as u32) {
                if let Some(first_op) = read_u16(rom, target) {
                    // Verify it looks like a Thumb function prologue (PUSH {..., lr} = 0xB5xx)
                    if (first_op & 0xFF00) == 0xB500 {
                        queue.push_back((target, IsaMode::Thumb));
                    }
                }
            }
        }
        off += 2;
    }

    // 3. BFS to collect up to MAX_FUNCS unique functions
    while let Some((addr, mode)) = queue.pop_front() {
        if funcs.len() >= MAX_FUNCS {
            break;
        }
        if funcs.contains_key(&addr) {
            continue;
        }
        funcs.insert(addr, mode);

        // Scan body for nested Thumb BL targets
        if mode == IsaMode::Thumb {
            let mut pc = addr;
            for _ in 0..MAX_INSTRS_PER_FUNC {
                let Some(hw) = read_u16(rom, pc) else { break };
                if (hw & 0xF800) == 0xF000 {
                    if let Some(hw2) = read_u16(rom, pc + 2) {
                        if (hw2 & 0xF800) == 0xF800 {
                            let mut hi = (hw & 0x7FF) as i32;
                            if (hi & 0x400) != 0 { hi |= !0x7FF; }
                            let lo = ((hw2 & 0x7FF) as u32) << 1;
                            let target = pc.wrapping_add(4).wrapping_add((hi << 12) as u32).wrapping_add(lo);
                            if target >= ROM_BASE + 0xC0 && target < ROM_BASE + (rom.len() as u32) && !funcs.contains_key(&target) {
                                queue.push_back((target, IsaMode::Thumb));
                            }
                            pc += 4;
                            continue;
                        }
                    }
                }
                // Stop at POP {..., pc} or BX lr
                if (hw & 0xFF00) == 0xBD00 || hw == 0x4770 {
                    break;
                }
                pc += 2;
            }
        }
    }

    funcs
}

/// Emit native Rust code for a Thumb instruction if it's a common fast-path op,
/// or fall back to exact `gba.exec_thumb(0xXXXX)` with PC already advanced.
fn emit_thumb_instr(out: &mut String, pc: u32, hw: u16) -> (bool, u32) {
    let next_pc = pc.wrapping_add(2);
    // Purely inline fast-path for common Thumb ALU/MOV/LDR/STR/PUSH/POP/B/CMP instructions
    if (hw & 0xF800) == 0x2000 {
        // MOV Rd, #imm8
        let rd = (hw >> 8) & 7;
        let imm = hw & 0xFF;
        out.push_str(&format!(
            "    gba.cpu.r[{rd}] = {imm}; gba.cpu.set_nz({imm}); gba.cpu.r[15] = 0x{next_pc:08X}; cyc += 1;\n"
        ));
        return (false, 2);
    }
    if (hw & 0xF800) == 0x2800 {
        // CMP Rd, #imm8
        let rd = (hw >> 8) & 7;
        let imm = hw & 0xFF;
        out.push_str(&format!(
            "    let a = gba.cpu.r[{rd}]; gba.cpu.sub_with_flags(a, {imm}, true, true); gba.cpu.r[15] = 0x{next_pc:08X}; cyc += 1;\n"
        ));
        return (false, 2);
    }
    if (hw & 0xF800) == 0x3000 {
        // ADD Rd, #imm8
        let rd = (hw >> 8) & 7;
        let imm = hw & 0xFF;
        out.push_str(&format!(
            "    let a = gba.cpu.r[{rd}]; gba.cpu.r[{rd}] = gba.cpu.add_with_flags(a, {imm}, false, true); gba.cpu.r[15] = 0x{next_pc:08X}; cyc += 1;\n"
        ));
        return (false, 2);
    }
    if (hw & 0xF800) == 0x3800 {
        // SUB Rd, #imm8
        let rd = (hw >> 8) & 7;
        let imm = hw & 0xFF;
        out.push_str(&format!(
            "    let a = gba.cpu.r[{rd}]; gba.cpu.r[{rd}] = gba.cpu.sub_with_flags(a, {imm}, true, true); gba.cpu.r[15] = 0x{next_pc:08X}; cyc += 1;\n"
        ));
        return (false, 2);
    }
    if (hw & 0xF800) == 0x4800 {
        // LDR Rd, [PC, #imm8*4]
        let rd = (hw >> 8) & 7;
        let off = ((hw & 0xFF) as u32) << 2;
        let pool_addr = (next_pc.wrapping_add(2) & !3).wrapping_add(off);
        out.push_str(&format!(
            "    gba.cpu.r[{rd}] = gba.read32(0x{pool_addr:08X}); gba.cpu.r[15] = 0x{next_pc:08X}; cyc += 3;\n"
        ));
        return (false, 2);
    }
    if hw == 0x4770 {
        // BX lr -> return from function!
        out.push_str("    let lr = gba.cpu.r[14]; if (lr & 1) != 0 { gba.cpu.cpsr |= crate::cpu::FLAG_T; gba.cpu.r[15] = lr & !1; } else { gba.cpu.cpsr &= !crate::cpu::FLAG_T; gba.cpu.r[15] = lr & !3; } cyc += 3; return cyc;\n");
        return (true, 2);
    }

    // Check if instruction modifies control flow (branches, SWI, POP {pc}, Hi-reg PC, BX)
    let is_branch = (hw & 0xF000) == 0xD000
        || (hw & 0xE000) == 0xE000
        || (hw & 0xFF00) == 0xBD00
        || (hw & 0xFF87) == 0x4700
        || ((hw & 0xFC00) == 0x4400 && (hw & 0x0087) == 0x0087);

    out.push_str(&format!(
        "    gba.cpu.r[15] = 0x{next_pc:08X}; cyc += gba.exec_thumb(0x{hw:04X});\n"
    ));
    if is_branch {
        out.push_str("    return cyc;\n");
    }
    (is_branch, 2)
}

fn emit_thumb_function(out: &mut String, rom: &[u8], start: u32) -> usize {
    out.push_str(&format!("fn sub_{start:08x}(gba: &mut Gba, budget: u32) -> u32 {{\n"));
    out.push_str("    let mut cyc = 0u32;\n");

    let mut pc = start;
    let mut emitted = 0usize;
    let mut visited = BTreeSet::new();

    for _ in 0..MAX_INSTRS_PER_FUNC {
        if !visited.insert(pc) {
            break;
        }
        let Some(hw) = read_u16(rom, pc) else { break };
        emitted += 1;

        let (terminated, step) = emit_thumb_instr(out, pc, hw);
        out.push_str("    gba.cpu.aot_instructions += 1;\n");
        if terminated {
            break;
        }
        out.push_str("    if cyc >= budget { return cyc; }\n");
        pc = pc.wrapping_add(step);
    }

    out.push_str("    cyc\n}\n\n");
    emitted
}

fn emit_arm_function(out: &mut String, rom: &[u8], start: u32) -> usize {
    out.push_str(&format!("fn sub_{start:08x}(gba: &mut Gba, budget: u32) -> u32 {{\n"));
    out.push_str("    let mut cyc = 0u32;\n");
    let mut pc = start;
    let mut emitted = 0usize;

    for _ in 0..32 {
        let Some(word) = read_u32(rom, pc) else { break };
        let next_pc = pc.wrapping_add(4);
        emitted += 1;
        out.push_str(&format!(
            "    gba.cpu.r[15] = 0x{next_pc:08X}; cyc += gba.exec_arm(0x{word:08X}); gba.cpu.aot_instructions += 1;\n"
        ));
        // Stop on any branch/BX/SWI/PC-write
        let is_ctrl = (word & 0x0E00_0000) == 0x0A00_0000
            || (word & 0x0FFF_FFF0) == 0x012F_FF10
            || (word & 0x0F00_0000) == 0x0F00_0000
            || (((word >> 12) & 0xF) == 15);
        if is_ctrl {
            out.push_str("    return cyc;\n");
            break;
        }
        out.push_str("    if cyc >= budget { return cyc; }\n");
        pc = next_pc;
    }

    out.push_str("    cyc\n}\n\n");
    emitted
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let rom_path = args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("rom/khcom_eu.gba"));
    let out_path = args.get(2).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("crates/khcom-runtime/src/generated.rs"));

    let rom = fs::read(&rom_path).expect("Failed to read GBA ROM");
    let title = String::from_utf8_lossy(&rom[0xA0..0xAC]);
    let code = String::from_utf8_lossy(&rom[0xAC..0xB0]);
    println!("[khcom-recomp] Loaded ROM: {} ({}) - {} bytes", title.trim(), code, rom.len());

    let funcs = discover_functions(&rom);
    println!("[khcom-recomp] Discovered {} ARM/Thumb functions for static AOT lifting", funcs.len());

    let mut out = String::with_capacity(2 * 1024 * 1024);
    out.push_str("// AUTO-GENERATED BY khcom-recomp — DO NOT EDIT MANUALLY\n");
    out.push_str("// Target: Kingdom Hearts: Chain of Memories (Europe) [B8CP]\n\n");
    out.push_str("#![allow(dead_code, unused_variables, unused_assignments, unreachable_code)]\n");
    out.push_str("use crate::Gba;\n\n");
    out.push_str(&format!("pub const RECOMPILED_FUNC_COUNT: usize = {};\n\n", funcs.len()));

    let mut total_instrs = 0usize;
    let mut thumb_entries = Vec::new();
    let mut arm_entries = Vec::new();

    for (&addr, &mode) in &funcs {
        match mode {
            IsaMode::Thumb => {
                total_instrs += emit_thumb_function(&mut out, &rom, addr);
                thumb_entries.push(addr);
            }
            IsaMode::Arm => {
                total_instrs += emit_arm_function(&mut out, &rom, addr);
                arm_entries.push(addr);
            }
        }
    }

    out.push_str("#[inline]\n");
    out.push_str("pub fn try_exec_aot(gba: &mut Gba, budget: u32) -> Option<u32> {\n");
    out.push_str("    let pc = gba.cpu.r[15];\n");
    out.push_str("    if (pc >> 24) != 0x08 { return None; }\n");
    out.push_str("    if gba.cpu.is_thumb() {\n");
    out.push_str("        match pc & !1 {\n");
    for addr in &thumb_entries {
        out.push_str(&format!("            0x{addr:08X} => {{ gba.cpu.aot_calls += 1; Some(sub_{addr:08x}(gba, budget)) }}\n"));
    }
    out.push_str("            _ => None,\n");
    out.push_str("        }\n");
    out.push_str("    } else {\n");
    out.push_str("        match pc & !3 {\n");
    for addr in &arm_entries {
        out.push_str(&format!("            0x{addr:08X} => {{ gba.cpu.aot_calls += 1; Some(sub_{addr:08x}(gba, budget)) }}\n"));
    }
    out.push_str("            _ => None,\n");
    out.push_str("        }\n");
    out.push_str("    }\n");
    out.push_str("}\n");

    fs::write(&out_path, out).expect("Failed to write generated.rs");
    println!(
        "[khcom-recomp] Emitted {} functions ({} Thumb, {} ARM, {} lifted instructions) -> {}",
        funcs.len(),
        thumb_entries.len(),
        arm_entries.len(),
        total_instrs,
        out_path.display()
    );
}
