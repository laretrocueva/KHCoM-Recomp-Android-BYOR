package com.khcom.recomp;

public final class NativeCore {
    static {
        System.loadLibrary("khcom_recomp");
    }

    public static final int KEY_A      = 1 << 0;
    public static final int KEY_B      = 1 << 1;
    public static final int KEY_SELECT = 1 << 2;
    public static final int KEY_START  = 1 << 3;
    public static final int KEY_RIGHT  = 1 << 4;
    public static final int KEY_LEFT   = 1 << 5;
    public static final int KEY_UP     = 1 << 6;
    public static final int KEY_DOWN   = 1 << 7;
    public static final int KEY_R      = 1 << 8;
    public static final int KEY_L      = 1 << 9;

    public static final int AUDIO_GBA_ORIGINAL  = 0;
    public static final int AUDIO_STUDIO_CRISP  = 1;
    public static final int AUDIO_ORCHESTRAL_HD = 2; // Sinfónico Melódico (KH HD)
    public static final int AUDIO_PIANO_STRINGS = 3; // Piano & Cuerdas (Íntimo)

    public static final int COLOR_ORIGINAL      = 0;
    public static final int COLOR_KH_VIBRANT    = 1;
    public static final int COLOR_GBA_LCD       = 2;

    public static final int CHEAT_INF_HP        = 1 << 0;
    public static final int CHEAT_MAX_MOOGLE    = 1 << 1;
    public static final int CHEAT_MAX_CP        = 1 << 2;
    public static final int CHEAT_FAST_EXP      = 1 << 3;

    public static native boolean nativeInit(byte[] romData);
    public static native void nativeSetKeys(int mask);
    public static native void nativeSetWidescreen(boolean enabled);
    public static native void nativeSetScreenAspect(int aspectX1000);
    public static native void nativeSetEnhancedAudio(boolean enabled);
    public static native void nativeSetAudioMode(int mode);
    public static native void nativeSetColorMode(int mode);
    public static native void nativeSetCheatFlags(int flags);
    public static native boolean nativeAddRawCheat(byte[] utf8Code);
    public static native void nativeClearRawCheats();
    public static native int nativeGetRawCheatCount();
    public static native void nativeSetVoiceDubEnabled(boolean enabled);
    public static native int nativePollVoiceEvent();
    public static native byte[] nativePollDialogue();
    public static native int nativeRunFrame(int[] videoOut, short[] audioOut);
    public static native int nativeGetFrameWidth();
    public static native int nativeGetRecompStats(int which);
    public static native void nativeLoadSram(byte[] data);
    public static native byte[] nativeSaveSramIfDirty();
    public static native byte[] nativeSaveState();
    public static native boolean nativeLoadState(byte[] data);
}
