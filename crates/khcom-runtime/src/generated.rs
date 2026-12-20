// Clean BYOR placeholder.
// Run `cargo run --release -p khcom-recomp -- <path/to/your_rom.gba>` to lift AOT functions.
use crate::Gba;

pub const RECOMPILED_FUNC_COUNT: usize = 0;

#[inline]
pub fn try_exec_aot(_gba: &mut Gba, _budget: u32) -> Option<u32> {
    None
}
