// Zero-dependency JNI bridge for Android (libkhcom_recomp.so)
// Package: com.khcom.recomp.NativeCore

#![allow(non_snake_case, non_camel_case_types)]

use khcom_runtime::Gba;
use std::ffi::c_void;
use std::sync::Mutex;

type JNIEnv = *const *const JNINativeInterface;
type jclass = *mut c_void;
type jbyteArray = *mut c_void;
type jintArray = *mut c_void;
type jshortArray = *mut c_void;
type jboolean = u8;
type jint = i32;
type jbyte = i8;
type jshort = i16;
type jsize = i32;

#[repr(C)]
pub struct JNINativeInterface {
    _reserved: [*const c_void; 4],
    _fns1: [*const c_void; 167],
    // Index 171: GetArrayLength
    GetArrayLength: unsafe extern "C" fn(JNIEnv, *mut c_void) -> jsize,
    _fns2: [*const c_void; 4],
    // Index 176: NewByteArray
    NewByteArray: unsafe extern "C" fn(JNIEnv, jsize) -> jbyteArray,
    _fns3: [*const c_void; 7],
    // Index 184: GetByteArrayElements
    GetByteArrayElements: unsafe extern "C" fn(JNIEnv, jbyteArray, *mut jboolean) -> *mut jbyte,
    _fns4: [*const c_void; 7],
    // Index 192: ReleaseByteArrayElements
    ReleaseByteArrayElements: unsafe extern "C" fn(JNIEnv, jbyteArray, *mut jbyte, jint),
    _fns5: [*const c_void; 7],
    // Index 200: GetByteArrayRegion
    GetByteArrayRegion: unsafe extern "C" fn(JNIEnv, jbyteArray, jsize, jsize, *mut jbyte),
    _fns6: [*const c_void; 7],
    // Index 208: SetByteArrayRegion
    SetByteArrayRegion: unsafe extern "C" fn(JNIEnv, jbyteArray, jsize, jsize, *const jbyte),
    _fns7: [*const c_void; 1],
    // Index 210: SetShortArrayRegion
    SetShortArrayRegion: unsafe extern "C" fn(JNIEnv, jshortArray, jsize, jsize, *const jshort),
    // Index 211: SetIntArrayRegion
    SetIntArrayRegion: unsafe extern "C" fn(JNIEnv, jintArray, jsize, jsize, *const jint),
}

static CORE: Mutex<Option<Gba>> = Mutex::new(None);

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeInit(
    env: JNIEnv,
    _cls: jclass,
    rom_arr: jbyteArray,
) -> jboolean {
    if rom_arr.is_null() {
        return 0;
    }
    let funcs = &**env;
    let len = (funcs.GetArrayLength)(env, rom_arr);
    if len <= 0 {
        return 0;
    }
    let mut rom = vec![0u8; len as usize];
    (funcs.GetByteArrayRegion)(env, rom_arr, 0, len, rom.as_mut_ptr() as *mut jbyte);

    let gba = Gba::new(rom);
    let mut guard = CORE.lock().unwrap();
    *guard = Some(gba);
    1
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeSetKeys(
    _env: JNIEnv,
    _cls: jclass,
    mask: jint,
) {
    if let Some(ref mut gba) = *CORE.lock().unwrap() {
        gba.set_keys((mask & 0x03FF) as u16);
    }
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeSetWidescreen(
    _env: JNIEnv,
    _cls: jclass,
    enabled: jboolean,
) {
    if let Some(ref mut gba) = *CORE.lock().unwrap() {
        gba.set_widescreen(enabled != 0);
    }
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeSetScreenAspect(
    _env: JNIEnv,
    _cls: jclass,
    aspect_x1000: jint,
) {
    if let Some(ref mut gba) = *CORE.lock().unwrap() {
        gba.set_screen_aspect(aspect_x1000 as f32 / 1000.0);
    }
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeSetEnhancedAudio(
    _env: JNIEnv,
    _cls: jclass,
    enabled: jboolean,
) {
    if let Some(ref mut gba) = *CORE.lock().unwrap() {
        gba.set_enhanced_audio(enabled != 0);
    }
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeSetAudioMode(
    _env: JNIEnv,
    _cls: jclass,
    mode: jint,
) {
    if let Some(ref mut gba) = *CORE.lock().unwrap() {
        gba.set_audio_mode(mode.clamp(0, 3) as u8);
    }
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeSetColorMode(
    _env: JNIEnv,
    _cls: jclass,
    mode: jint,
) {
    if let Some(ref mut gba) = *CORE.lock().unwrap() {
        gba.set_color_mode(mode.clamp(0, 2) as u8);
    }
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeSetCheatFlags(
    _env: JNIEnv,
    _cls: jclass,
    flags: jint,
) {
    if let Some(ref mut gba) = *CORE.lock().unwrap() {
        gba.set_cheat_flags(flags as u32);
    }
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeAddRawCheat(
    env: JNIEnv,
    _cls: jclass,
    utf8_bytes: jbyteArray,
) -> jboolean {
    if utf8_bytes.is_null() { return 0; }
    let mut guard = CORE.lock().unwrap();
    let Some(ref mut gba) = *guard else { return 0; };
    let funcs = &**env;
    let len = (funcs.GetArrayLength)(env, utf8_bytes);
    if len <= 0 || len > 256 { return 0; }
    let mut buf = vec![0u8; len as usize];
    (funcs.GetByteArrayRegion)(env, utf8_bytes, 0, len, buf.as_mut_ptr() as *mut jbyte);
    let Ok(s) = std::str::from_utf8(&buf) else { return 0; };
    if gba.add_raw_cheat(s) { 1 } else { 0 }
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeClearRawCheats(
    _env: JNIEnv,
    _cls: jclass,
) {
    if let Some(ref mut gba) = *CORE.lock().unwrap() {
        gba.clear_raw_cheats();
    }
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeGetRawCheatCount(
    _env: JNIEnv,
    _cls: jclass,
) -> jint {
    if let Some(ref gba) = *CORE.lock().unwrap() {
        return gba.cheats.raw_code_count() as jint;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeSetVoiceDubEnabled(
    _env: JNIEnv,
    _cls: jclass,
    enabled: jboolean,
) {
    if let Some(ref mut gba) = *CORE.lock().unwrap() {
        gba.voice.enabled = enabled != 0;
    }
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativePollVoiceEvent(
    _env: JNIEnv,
    _cls: jclass,
) -> jint {
    if let Some(ref mut gba) = *CORE.lock().unwrap() {
        return gba.voice.poll_event();
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativePollDialogue(
    env: JNIEnv,
    _cls: jclass,
) -> jbyteArray {
    let mut guard = CORE.lock().unwrap();
    let Some(ref mut gba) = *guard else { return std::ptr::null_mut(); };
    let Some((char_id, text)) = gba.voice.poll_dialogue() else {
        return std::ptr::null_mut();
    };
    let mut payload = Vec::with_capacity(1 + text.len());
    payload.push(char_id);
    payload.extend_from_slice(text.as_bytes());
    let funcs = &**env;
    let arr = (funcs.NewByteArray)(env, payload.len() as jsize);
    if !arr.is_null() {
        (funcs.SetByteArrayRegion)(env, arr, 0, payload.len() as jsize, payload.as_ptr() as *const jbyte);
    }
    arr
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeRunFrame(
    env: JNIEnv,
    _cls: jclass,
    video_out: jintArray,
    audio_out: jshortArray,
) -> jint {
    let mut guard = CORE.lock().unwrap();
    let Some(ref mut gba) = *guard else {
        return 0;
    };

    gba.run_frame();

    let funcs = &**env;
    if !video_out.is_null() {
        let (fb, _w, _h) = gba.framebuffer();
        let cap = (funcs.GetArrayLength)(env, video_out).max(0) as usize;
        let copy_len = fb.len().min(cap);
        (funcs.SetIntArrayRegion)(env, video_out, 0, copy_len as jsize, fb.as_ptr() as *const jint);
    }

    let samples = gba.apu.take_samples();
    let mut copied_audio = 0i32;
    if !audio_out.is_null() && !samples.is_empty() {
        let cap = (funcs.GetArrayLength)(env, audio_out).max(0) as usize;
        let copy_len = samples.len().min(cap);
        (funcs.SetShortArrayRegion)(env, audio_out, 0, copy_len as jsize, samples.as_ptr());
        copied_audio = copy_len as i32;
    }
    copied_audio
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeGetFrameWidth(
    _env: JNIEnv,
    _cls: jclass,
) -> jint {
    if let Some(ref gba) = *CORE.lock().unwrap() {
        let (_, w, _) = gba.framebuffer();
        return w as jint;
    }
    240
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeGetRecompStats(
    _env: JNIEnv,
    _cls: jclass,
    which: jint,
) -> jint {
    if let Some(ref gba) = *CORE.lock().unwrap() {
        return match which {
            0 => Gba::recompiled_function_count() as jint,
            1 => (gba.cpu.aot_calls & 0x7FFF_FFFF) as jint,
            2 => {
                let total = gba.cpu.aot_instructions + gba.cpu.interp_instructions;
                if total == 0 { 0 } else { ((gba.cpu.aot_instructions * 100) / total) as jint }
            }
            _ => (gba.frame_count & 0x7FFF_FFFF) as jint,
        };
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeLoadSram(
    env: JNIEnv,
    _cls: jclass,
    data: jbyteArray,
) {
    if data.is_null() { return; }
    let mut guard = CORE.lock().unwrap();
    let Some(ref mut gba) = *guard else { return; };
    let funcs = &**env;
    let len = (funcs.GetArrayLength)(env, data).max(0) as usize;
    let n = len.min(gba.mem.sram.len());
    (funcs.GetByteArrayRegion)(env, data, 0, n as jsize, gba.mem.sram.as_mut_ptr() as *mut jbyte);
    gba.mem.sram_dirty = false;
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeSaveSramIfDirty(
    env: JNIEnv,
    _cls: jclass,
) -> jbyteArray {
    let mut guard = CORE.lock().unwrap();
    let Some(ref mut gba) = *guard else { return std::ptr::null_mut(); };
    if !gba.mem.sram_dirty {
        return std::ptr::null_mut();
    }
    gba.mem.sram_dirty = false;
    let funcs = &**env;
    let len = gba.mem.sram.len() as jsize;
    let arr = (funcs.NewByteArray)(env, len);
    if !arr.is_null() {
        (funcs.SetByteArrayRegion)(env, arr, 0, len, gba.mem.sram.as_ptr() as *const jbyte);
    }
    arr
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeSaveState(
    env: JNIEnv,
    _cls: jclass,
) -> jbyteArray {
    let guard = CORE.lock().unwrap();
    let Some(ref gba) = *guard else { return std::ptr::null_mut(); };
    let bytes = gba.save_state();
    let funcs = &**env;
    let arr = (funcs.NewByteArray)(env, bytes.len() as jsize);
    if !arr.is_null() {
        (funcs.SetByteArrayRegion)(env, arr, 0, bytes.len() as jsize, bytes.as_ptr() as *const jbyte);
    }
    arr
}

#[no_mangle]
pub unsafe extern "C" fn Java_com_khcom_recomp_NativeCore_nativeLoadState(
    env: JNIEnv,
    _cls: jclass,
    data: jbyteArray,
) -> jboolean {
    if data.is_null() { return 0; }
    let mut guard = CORE.lock().unwrap();
    let Some(ref mut gba) = *guard else { return 0; };
    let funcs = &**env;
    let len = (funcs.GetArrayLength)(env, data);
    if len <= 0 { return 0; }
    let mut buf = vec![0u8; len as usize];
    (funcs.GetByteArrayRegion)(env, data, 0, len, buf.as_mut_ptr() as *mut jbyte);
    if gba.load_state(&buf) { 1 } else { 0 }
}
