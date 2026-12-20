# Kingdom Hearts: Chain of Memories — HD Recomp for Android (BYOR)

Recompilador estático ARM7TDMI → Rust nativo (`arm64-v8a`) + runtime GBA remasterizado + frontend moderno Android **BYOR (Bring Your Own ROM)** con soporte nativo de **doble pantalla** para **Anbernic RG DDS** y **AYN Thor**.

> **Nota legal (BYOR):** Este repositorio **no incluye ninguna ROM ni BIOS** con derechos de autor. Debes aportar tu propia copia legal de *Kingdom Hearts: Chain of Memories* (`.gba`, EUR `B8CP` / USA `B8CE` / JPN `B8CJ`) mediante el selector integrado en la app.

---

## Características principales

### Recompilación Estática + Runtime GBA (Rust)
- **`khcom-recomp`**: analiza tu ROM `.gba`, descubre funciones ARM/Thumb y genera código Rust nativo AOT (`crates/khcom-runtime/src/generated.rs`).
- **`khcom-runtime`**: CPU ARM7TDMI híbrida (AOT nativo + fallback completo para código dinámico en IWRAM/EWRAM), temporización exacta a **280,896 ciclos/frame** (`cycle_debt` sin deriva en FIFOs DirectSound), DMA 0–3, Timers 0–3, BIOS HLE completa, guardado `SRAM_F_V103` y Save States binarios.

### Gráficos HD & 7 Shaders OpenGL ES 2.0 en caliente
- **Widescreen Adaptativo sin franjas**: se ajusta automáticamente al ratio de tu pantalla (`266×160` en 5:3 **Anbernic RG DDS**, `284×160` en 16:9 **AYN Thor**) en mapas de scroll (512 px), manteniendo menús y FMVs limpios sin barras negras.
- **Remaster de Color HD (LUT 32K)**: `KH Vibrant HD`, `GBA SP Clásico`, `Original`.
- **7 Shaders GLSL cambiables en vivo**:
  1. `FHD 2D-HD (2.5D+Bloom)` — reconstrucción vectorial de bordes + mapa de normales Sobel 2.5D + bloom dorado KH + tone-mapping fílmico.
  2. `FHD 2D Vector (Nítido)` — bordes HD + *Contrast-Adaptive Sharpening*.
  3. `Dot-Matrix GBA Color` — matriz de puntos redondeados con subpíxeles R/G/B estilo GBA SP AGS-101.
  4. `Sharp Pixel HD`
  5. `LCD 3x Retro`
  6. `CRT Scanlines`
  7. `Suave Bilineal`

### Audio Remasterizado a 48 kHz nativos
- Hilo dedicado `URGENT_AUDIO` con ring-buffer y pre-roll de 45 ms (`0` underruns) + de-clicker DirectSound.
- **4 perfiles musicales en caliente**:
  - `Sinfónico Melódico (KH HD)` (excitador armónico en piano/violines + EQ Yoko Shimomura + reverb de sala de conciertos + estéreo Mid-Side).
  - `Piano & Cuerdas (Íntimo)`
  - `Estudio Claro`
  - `GBA Original`

### Soporte Nativo Dual-Screen (Anbernic RG DDS & AYN Thor)
- Detecta automáticamente la pantalla inferior (`DisplayManager` + `Presentation`), dejando la **pantalla superior 100% limpia** y mostrando en la **pantalla inferior táctil** (sin pausar el juego):
  - **MAPA**: rastreador interactivo 5×5 de los 13 pisos de Castillo del Olvido + guía de Naipes de Mapa.
  - **NAIPES**: referencia rápida de combinaciones de *Naipes Truco (Sleights)* en combate.
  - **AJUSTES**: Save/Load States (3 slots), Fast-Forward (`1x/2x/3x`), Shaders, Color, Aspecto, Melodías y BYOR.
  - **TRUCOS**: switches en caliente (HP Infinito, Puntos Moogle 99,999, CP Máximo, EXP Boost + inyector Raw/CodeBreaker).

### Doblaje en Español (`es-ES`)
- Pack offline integrado de voces de combate y frases icónicas (*Sora, Donald, Goofy, Riku, Axel, Naminé, Marluxia*) + extractor de diálogos ISO-8859-1 en vivo compatible con **Sherpa-ONNX `es_ES`** / Android Neural TTS.

---

## Cómo compilar el APK BYOR

### Requisitos
- **Rust** (`rustup target add aarch64-linux-android`)
- **Android SDK** (API 34 + `build-tools;34.0.0`) + **Android NDK** (`26.1.10909125`)
- **JDK 17**

### Pasos
1. Configura tu linker NDK en `.cargo/config.toml`:
   ```toml
   [target.aarch64-linux-android]
   linker = "<ANDROID_NDK>/toolchains/llvm/prebuilt/<host>/bin/clang"
   rustflags = ["-C", "link-arg=--target=aarch64-linux-android24"]
   ```
2. *(Opcional)* Si quieres levantar funciones AOT de tu propia ROM antes de compilar:
   ```bash
   cargo run --release -p khcom-recomp -- ruta/a/tu_rom.gba
   ```
3. Compila el APK **BYOR** firmado para `arm64-v8a`:
   ```powershell
   .\android\build-apk.ps1 -Byor
   ```
   El APK resultante se generará en `dist/KHCoM-Recomp-BYOR-arm64.apk`.
