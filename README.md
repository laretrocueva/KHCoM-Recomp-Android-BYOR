<div align="center">

<img src="docs/assets/icon.png" alt="KH:CoM HD Recomp Emblem" width="136" height="136" />

# Kingdom Hearts: Chain of Memories — HD Recomp (Android BYOR)

**Recompilador estático ARM7TDMI → Rust nativo (`arm64-v8a`) · Remaster HD 2D/2.5D · Audio Sinfónico 48 kHz · Soporte Nativo Dual-Screen**

[![Release](https://img.shields.io/github/v/release/laretrocueva/KHCoM-Recomp-Android-BYOR?style=for-the-badge&color=F2C96B&labelColor=0D152B)](https://github.com/laretrocueva/KHCoM-Recomp-Android-BYOR/releases/latest)
[![Platform](https://img.shields.io/badge/Android-arm64--v8a%20(API%2024%2B)-3DDC84?style=for-the-badge&logo=android&logoColor=white&labelColor=0D152B)](#instalación-rápida-byor)
[![Rust](https://img.shields.io/badge/Core-Rust%20Native-DEA584?style=for-the-badge&logo=rust&logoColor=white&labelColor=0D152B)](#arquitectura)
[![OpenGL ES](https://img.shields.io/badge/Shaders-OpenGL%20ES%202.0%20(7x)-63D2FF?style=for-the-badge&logo=opengl&logoColor=white&labelColor=0D152B)](#shaders-y-gráficos-hd)
[![Dual Screen](https://img.shields.io/badge/Dual--Screen-RG%20DDS%20%7C%20AYN%20Thor-B388FF?style=for-the-badge&labelColor=0D152B)](#soporte-nativo-dual-screen)
[![License](https://img.shields.io/badge/License-MIT-9EB0D6?style=for-the-badge&labelColor=0D152B)](LICENSE)

[**Descargar APK (BYOR)**](https://github.com/laretrocueva/KHCoM-Recomp-Android-BYOR/releases/latest) · [**Arquitectura**](#arquitectura) · [**Dual-Screen**](#soporte-nativo-dual-screen) · [**Compilar desde código**](#compilar-desde-el-código-fuente)

</div>

---

## Descripción

**KH:CoM HD Recomp (BYOR)** es un proyecto *Bring Your Own ROM* en **Rust + Android (OpenGL ES 2.0)** que combina un **recompilador estático ARM7TDMI → Rust nativo** con un runtime GBA de precisión exacta de ciclo (`280,896` ciclos/frame), diseñado para ofrecer una experiencia moderna y remasterizada de *Kingdom Hearts: Chain of Memories* en móviles Android y consolas portátiles de doble pantalla como **Anbernic RG DDS** y **AYN Thor**.

> **Aviso Legal (BYOR):** Este repositorio **no contiene ni distribuye ninguna ROM, BIOS ni material con derechos de autor**. La aplicación incluye un selector nativo para cargar tu propia copia legal en formato `.gba` (Europa `B8CP`, USA `B8CE` o Japón `B8CJ`).

---

## Comparativa: GBA Original vs. HD Recomp

| Característica | GBA Hardware Original | KH:CoM HD Recomp (Android) |
| :--- | :--- | :--- |
| **Resolución / Aspecto** | `240×160` (3:2 fijo) | **Widescreen Adaptativo sin franjas** (`266×160` en 5:3 · `284×160` en 16:9) |
| **Pipeline Gráfico** | Píxeles raw sin filtros | **7 Shaders GLSL en vivo** (`FHD 2D-HD 2.5D+Bloom`, `FHD 2D Vector`, `Dot-Matrix GBA Color`, `CRT`, `LCD 3x`...) + **3 LUTs de color** |
| **Audio** | 15.7 kHz 8-bit con siseo | **48 kHz nativo** · hilo `URGENT_AUDIO` (0 underruns) · **4 perfiles melódicos** con excitador armónico y reverb sinfónica |
| **Doble Pantalla** | No soportado | **Nativo (`DisplayManager` + `Presentation`)** para Anbernic RG DDS y AYN Thor |
| **Voces en Español** | Solo texto en historia | **Pack `es-ES` offline** de combate + **extractor de diálogos ISO-8859-1** compatible con Sherpa-ONNX / Neural TTS |
| **Calidad de Vida** | Guardado único en sala | **3 Save States con fecha**, Fast-Forward `1x/2x/3x`, **Trucos en caliente** + inyector CodeBreaker/Raw, mando Bluetooth/USB |

---

## Soporte Nativo Dual-Screen

Probado directamente en hardware real (**Anbernic RG DDS** `1200×720` + `960×720` táctil) y diseñado también para **AYN Thor** (`1920×1080` AMOLED + `3.92"` táctil):

<div align="center">
<table>
  <tr>
    <td align="center" width="52%">
      <img src="docs/assets/gameplay_top.png" alt="Pantalla Superior Anbernic RG DDS" width="100%" /><br/>
      <sub><b>Pantalla Superior (100% limpia)</b> — Sin botones ni HUD intrusivo, con shaders HD en vivo</sub>
    </td>
    <td align="center" width="48%">
      <img src="docs/assets/dual_screen_bottom.png" alt="Pantalla Inferior Táctil Dual-Screen" width="100%" /><br/>
      <sub><b>Pantalla Inferior Táctil (sin pausar)</b> — Mapa interactivo, Naipes Truco, Ajustes y Trucos en caliente</sub>
    </td>
  </tr>
</table>
</div>

- **Pestaña `MAPA`:** Cuadrícula táctil 5×5 para marcar salas visitadas (`✓`), Guardado (`S`), Moogle (`M`) y Jefe (`★`) en los 13 pisos de Castillo del Olvido + guía de Naipes de Mapa.
- **Pestaña `NAIPES`:** Referencia en combate de *Sleights* (*Hoja Veloz*, *Ars Arcanum*, *Lethal Frame*, *Ragnarok*, *Megafulgor*, *Tornado*, *Cura++*...).
- **Pestaña `AJUSTES`:** Save/Load States a 1 toque, Shaders, Color Remaster, Aspecto, Melodías, Fast-Forward, prueba de voces `es-ES` y BYOR.
- **Pestaña `TRUCOS`:** Switches en caliente (HP Infinito, Puntos Moogle 99,999, CP Máximo, EXP Boost) + inyector de códigos Raw/CodeBreaker (`820xxxxx yyyy`).

---

## Shaders y Gráficos HD

| Shader | Descripción |
| :--- | :--- |
| **`FHD 2D-HD (2.5D+Bloom)`** | Reconstrucción vectorial de bordes + mapa de normales Sobel 2.5D con iluminación direccional y brillo dorado + bloom KH + tone-mapping fílmico |
| **`FHD 2D Vector (Nítido)`** | Remaster 2D Full-HD limpio con suavizado de diagonales y *Contrast-Adaptive Sharpening* (CAS) |
| **`Dot-Matrix GBA Color`** | Matriz de puntos redondeados con tríada de subpíxeles RGB verticales estilo **GBA SP AGS-101** |
| **`Sharp Pixel HD`** | Escalado sub-píxel nítido sin shimmering |
| **`LCD 3x Retro`** | Rejilla LCD clásica de Game Boy Advance |
| **`CRT Scanlines`** | Líneas de escaneo con ligera curvatura y viñeteado |
| **`Suave Bilineal`** | Filtrado bilineal clásico |

---

## Remasterización de Audio (48 kHz)

- **Sincronización exacta:** Temporizador con `cycle_debt` (`280,896` ciclos/frame = `264 × 1,064` ciclos exactos para el mezclador de `B8CP`), eliminando al 100% la deriva de los FIFOs DirectSound.
- **Motor Android sin cortes:** Hilo dedicado `Process.THREAD_PRIORITY_URGENT_AUDIO`, buffer de 24 KB + ring-buffer de 32 KB con pre-roll de 45 ms (`0` underruns verificados en `AudioFlinger`).
- **4 Perfiles Musicales:** `Sinfónico Melódico (KH HD)` · `Piano & Cuerdas (Íntimo)` · `Estudio Claro` · `GBA Original`.

---

## Arquitectura

```mermaid
flowchart LR
    ROM["Tu ROM (.gba)\nBYOR"] --> RECOMP["khcom-recomp\n(Static ARM/Thumb AOT)"]
    RECOMP --> GEN["generated.rs\n(Funciones nativas Rust)"]
    GEN --> RT["khcom-runtime\n(ARM7TDMI + PPU + APU 48kHz\n+ DMA/Timers + Cheats + Voice)"]
    ROM --> RT
    RT --> JNI["khcom-android-jni\n(libkhcom_recomp.so arm64-v8a)"]
    JNI --> GL["GameGLView\n(OpenGL ES 2.0 · 7 Shaders)"]
    JNI --> AUD["AudioEngine\n(48 kHz URGENT_AUDIO)"]
    JNI --> VOX["SpanishVoiceEngine\n(Offline PCM + Sherpa-ONNX TTS)"]
    JNI --> DUAL["DualScreenPresentation\n(RG DDS / AYN Thor Bottom Screen)"]
```

---

## Atajos de Mando (Consolas de 1 Pantalla & Gamepads)

Pensado para **Retroid Pocket, Odin 2, Anbernic RG556 / RG Cube / RG406V** o cualquier mando Bluetooth/USB (al pulsar un botón físico se ocultan automáticamente los controles táctiles):

| Combinación | Acción en caliente |
| :--- | :--- |
| **`SELECT + START`** · **`L3 + R3`** · **`Atrás` / `Guía`** | Abrir / cerrar Menú Rápido (Partida, Gráficos, Audio, Trucos) |
| **`SELECT + R1`** | Guardado rápido (Slot 1) |
| **`SELECT + L1`** | Carga rápida (Slot 1) |
| **`SELECT + X`** | Cambiar Shader HD al vuelo |
| **`SELECT + B`** | Cambiar Perfil de Audio al vuelo |
| **`SELECT + A`** | Cambiar Aspecto (`Widescreen` / `3:2` / `Llenar`) |
| **`SELECT + Y`** · **`L2` / `R2`** | Alternar Fast-Forward (`1x` / `2x` / `3x`) |

---

## Instalación rápida (BYOR)

1. Descarga **`KHCoM-Recomp-BYOR-arm64.apk`** desde la sección de [**Releases**](https://github.com/laretrocueva/KHCoM-Recomp-Android-BYOR/releases/latest).
2. Instálalo en tu móvil Android, **Anbernic RG DDS** o **AYN Thor**.
3. Pulsa **`CARGAR ROM (.gba)`** en la pantalla de inicio moderna y selecciona tu copia legal de *Kingdom Hearts: Chain of Memories*.
4. *(Opcional — 100% diálogos hablados en español)* Instala un motor TTS `es_ES` offline como [Sherpa-ONNX `vits-piper-es_ES-davefx-medium`](https://k2-fsa.github.io/sherpa/onnx/tts/apk-engine.html) o *Servicios de voz de Google*.

---

## Compilar desde el código fuente

### Requisitos
- **Rust** (`rustup target add aarch64-linux-android`)
- **Android SDK** (API 34 + `build-tools;34.0.0`) y **Android NDK** (`26.1.10909125`)
- **JDK 17**

### Pasos
```powershell
# 1. Configura tu linker NDK en .cargo/config.toml:
# [target.aarch64-linux-android]
# linker = "<ANDROID_NDK>/toolchains/llvm/prebuilt/<host>/bin/clang"
# rustflags = ["-C", "link-arg=--target=aarch64-linux-android24"]

# 2. (Opcional) Levanta funciones AOT estáticas desde tu propia ROM:
cargo run --release -p khcom-recomp -- ruta/a/tu_rom.gba

# 3. Compila y firma el APK BYOR (arm64-v8a):
.\android\build-apk.ps1 -Byor
```

El APK firmado se genera en `dist/KHCoM-Recomp-BYOR-arm64.apk`.

---

## Licencia

Distribuido bajo licencia **MIT**. Consulta [LICENSE](LICENSE) para más información.  
*Kingdom Hearts* es marca registrada de Square Enix / Disney. Este es un proyecto independiente de ingeniería inversa y preservación sin afiliación oficial.
