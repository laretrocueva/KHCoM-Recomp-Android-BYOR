# Changelog

All notable changes to **KH:CoM HD Recomp Android (BYOR)** are documented in this file.

## [1.0.0-byor] - 2026-12-21

### Added
- **ARM7TDMI Static Recompiler (`khcom-recomp`)**: Discovers ARM/Thumb ROM functions and lifts them into native Rust AOT code.
- **Cycle-Exact GBA Runtime (`khcom-runtime`)**: Exact `280,896` cycles/frame (`cycle_debt`) preventing DirectSound FIFO drift, full PPU (Modes 0–5, Affine BG/OBJ, Windows, Blending), DMA 0–3, Timers 0–3, BIOS HLE, `SRAM_F_V103` persistence, and binary Save States.
- **Adaptive Widescreen PPU**: Dynamically adapts horizontal resolution (`266×160` on 5:3 displays like Anbernic RG DDS, `284×160` on 16:9 displays like AYN Thor) on 512 px scrolling maps while keeping 256 px menus and FMVs borderless and artifact-free.
- **7 Real-Time OpenGL ES 2.0 Shaders**: `FHD 2D-HD (2.5D+Bloom)`, `FHD 2D Vector (Nítido)`, `Dot-Matrix GBA Color`, `Sharp Pixel HD`, `LCD 3x Retro`, `CRT Scanlines`, and `Suave Bilineal`.
- **3 HD Color Grading LUTs**: `KH Vibrant HD`, `GBA SP Clásico`, and `Original`.
- **48 kHz Symphonic Melodic Audio Engine**: Dedicated `URGENT_AUDIO` thread with 45 ms pre-roll, zero underruns, DirectSound de-clicker, and 4 live profiles (`Sinfónico Melódico`, `Piano & Cuerdas`, `Estudio Claro`, `GBA Original`).
- **Native Dual-Screen Support (`DualScreenPresentation`)**: Automatic `DisplayManager` / `Presentation` companion for **Anbernic RG DDS** and **AYN Thor** with interactive Castle Oblivion Map Tracker, Sleights (Naipes Truco) guide, live settings, and hot cheats.
- **Live Cheat Engine**: Smart Guard hot toggles (Infinite HP, Max Moogle Points, Max CP, EXP Boost) + Raw / CodeBreaker GBA code injector.
- **Spanish (`es-ES`) Voice System**: Offline character voice pack + live ISO-8859-1 dialogue extractor compatible with Sherpa-ONNX / Android Neural TTS.
- **Modern BYOR Launcher UI**: Native Storage Access Framework `.gba` ROM picker, per-GameCode saves, Bluetooth/USB Gamepad auto-detection, and custom Kingdom Hearts emblem icon (`mdpi`–`xxxhdpi`).
