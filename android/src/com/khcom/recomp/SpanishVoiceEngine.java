package com.khcom.recomp;

import android.content.Context;
import android.content.Intent;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioTrack;
import android.net.Uri;
import android.speech.tts.TextToSpeech;
import android.util.Log;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Offline Spanish (es-ES) Character Voice Pack (Direct AudioTrack PCM, 100% reliable on Android 16)
 * + Sherpa-ONNX / Android Neural TTS Engine for 100% live story dialogue dubbing.
 */
public final class SpanishVoiceEngine {
    public static final int VOICE_SORA_ATTACK1   = 1;
    public static final int VOICE_SORA_ATTACK2   = 2;
    public static final int VOICE_SORA_ATTACK3   = 3;
    public static final int VOICE_SORA_FIRE      = 4;
    public static final int VOICE_SORA_BLIZZARD  = 5;
    public static final int VOICE_SORA_THUNDER   = 6;
    public static final int VOICE_SORA_CURE      = 7;
    public static final int VOICE_SORA_SLEIGHT   = 8;
    public static final int VOICE_DONALD_MAGIC   = 9;
    public static final int VOICE_GOOFY_CHARGE   = 10;
    public static final int VOICE_AXEL_QUOTE     = 11;
    public static final int VOICE_NAMINE_QUOTE   = 12;
    public static final int VOICE_RIKU_QUOTE     = 13;
    public static final int VOICE_MARLUXIA_QUOTE = 14;
    public static final int VOICE_SORA_FRIENDS   = 15;
    public static final int VOICE_SORA_VICTORY   = 16;
    public static final int VOICE_DONALD_CURE    = 17;

    private static final class PcmClip {
        final byte[] pcm;
        final int sampleRate;
        PcmClip(byte[] pcm, int sampleRate) {
            this.pcm = pcm;
            this.sampleRate = sampleRate;
        }
    }

    private final Map<Integer, PcmClip> clips = new HashMap<>();
    private final ExecutorService voiceExec = Executors.newSingleThreadExecutor();
    private TextToSpeech tts;
    private volatile boolean ttsReady = false;
    private volatile boolean enabled = true;
    private AudioTrack activeTrack;

    public SpanishVoiceEngine(Context ctx) {
        loadClip(ctx, VOICE_SORA_ATTACK1,   "voices_es/sora_attack1.wav");
        loadClip(ctx, VOICE_SORA_ATTACK2,   "voices_es/sora_attack2.wav");
        loadClip(ctx, VOICE_SORA_ATTACK3,   "voices_es/sora_attack3.wav");
        loadClip(ctx, VOICE_SORA_FIRE,      "voices_es/sora_fire.wav");
        loadClip(ctx, VOICE_SORA_BLIZZARD,  "voices_es/sora_blizzard.wav");
        loadClip(ctx, VOICE_SORA_THUNDER,   "voices_es/sora_thunder.wav");
        loadClip(ctx, VOICE_SORA_CURE,      "voices_es/sora_cure.wav");
        loadClip(ctx, VOICE_SORA_SLEIGHT,   "voices_es/sora_sleight.wav");
        loadClip(ctx, VOICE_SORA_VICTORY,   "voices_es/sora_victory.wav");
        loadClip(ctx, VOICE_SORA_FRIENDS,   "voices_es/sora_friends.wav");
        loadClip(ctx, VOICE_DONALD_MAGIC,   "voices_es/donald_magic.wav");
        loadClip(ctx, VOICE_DONALD_CURE,    "voices_es/donald_cure.wav");
        loadClip(ctx, VOICE_GOOFY_CHARGE,   "voices_es/goofy_charge.wav");
        loadClip(ctx, VOICE_RIKU_QUOTE,     "voices_es/riku_darkness.wav");
        loadClip(ctx, VOICE_AXEL_QUOTE,     "voices_es/axel_memorized.wav");
        loadClip(ctx, VOICE_NAMINE_QUOTE,   "voices_es/namine_remember.wav");
        loadClip(ctx, VOICE_MARLUXIA_QUOTE, "voices_es/marluxia_castle.wav");
        Log.i("KHCOM_VOICE", "Loaded " + clips.size() + " offline es-ES voice clips");

        // Initialize Sherpa-ONNX es_ES Neural TTS (or system default)
        try {
            TextToSpeech.OnInitListener onInit = status -> {
                if (status == TextToSpeech.SUCCESS && tts != null) {
                    int r1 = tts.setLanguage(new Locale("es", "ES"));
                    if (r1 == TextToSpeech.LANG_MISSING_DATA || r1 == TextToSpeech.LANG_NOT_SUPPORTED) {
                        tts.setLanguage(new Locale("spa", "ESP"));
                    }
                    ttsReady = true;
                    Log.i("KHCOM_VOICE", "TTS ready! engine=" + tts.getDefaultEngine());
                } else {
                    Log.w("KHCOM_VOICE", "TTS init failed status=" + status);
                }
            };
            tts = new TextToSpeech(ctx.getApplicationContext(), onInit, "com.k2fsa.sherpa.onnx.tts.engine");
        } catch (Throwable t) {
            try {
                tts = new TextToSpeech(ctx.getApplicationContext(), status -> {
                    if (status == TextToSpeech.SUCCESS && tts != null) {
                        tts.setLanguage(new Locale("es", "ES"));
                        ttsReady = true;
                    }
                });
            } catch (Throwable ignored) {}
        }
    }

    private void loadClip(Context ctx, int id, String assetPath) {
        try (InputStream is = ctx.getAssets().open(assetPath)) {
            ByteArrayOutputStream baos = new ByteArrayOutputStream(65536);
            byte[] buf = new byte[8192];
            int n;
            while ((n = is.read(buf)) > 0) baos.write(buf, 0, n);
            byte[] wav = baos.toByteArray();
            if (wav.length < 44) return;
            int sr = (wav[24] & 0xFF) | ((wav[25] & 0xFF) << 8)
                   | ((wav[26] & 0xFF) << 16) | ((wav[27] & 0xFF) << 24);
            if (sr < 8000 || sr > 48000) sr = 16000;
            // Find 'data' chunk
            int dataOff = 44;
            int dataLen = wav.length - 44;
            for (int i = 12; i < wav.length - 8; i++) {
                if (wav[i] == 'd' && wav[i + 1] == 'a' && wav[i + 2] == 't' && wav[i + 3] == 'a') {
                    dataLen = (wav[i + 4] & 0xFF) | ((wav[i + 5] & 0xFF) << 8)
                            | ((wav[i + 6] & 0xFF) << 16) | ((wav[i + 7] & 0xFF) << 24);
                    dataOff = i + 8;
                    if (dataOff + dataLen > wav.length) dataLen = wav.length - dataOff;
                    break;
                }
            }
            byte[] pcm = new byte[dataLen];
            System.arraycopy(wav, dataOff, pcm, 0, dataLen);
            clips.put(id, new PcmClip(pcm, sr));
        } catch (Throwable t) {
            Log.e("KHCOM_VOICE", "Failed loading " + assetPath + ": " + t);
        }
    }

    public void setEnabled(boolean en) {
        this.enabled = en;
    }

    public boolean isEnabled() {
        return enabled;
    }

    public boolean isNeuralTtsReady() {
        return ttsReady;
    }

    public void playEvent(int eventId) {
        if (!enabled || eventId <= 0) return;
        playClipInternal(eventId);
    }

    public void previewClip(int eventId) {
        playClipInternal(eventId);
    }

    private void playClipInternal(int eventId) {
        final PcmClip clip = clips.get(eventId);
        if (clip == null || clip.pcm.length == 0) {
            Log.w("KHCOM_VOICE", "Missing clip id=" + eventId);
            return;
        }
        voiceExec.execute(() -> {
            try {
                if (activeTrack != null) {
                    try { activeTrack.stop(); activeTrack.release(); } catch (Throwable ignored) {}
                    activeTrack = null;
                }
                int minBuf = AudioTrack.getMinBufferSize(
                    clip.sampleRate,
                    AudioFormat.CHANNEL_OUT_MONO,
                    AudioFormat.ENCODING_PCM_16BIT
                );
                int bufSize = Math.max(minBuf, clip.pcm.length);
                AudioTrack track = new AudioTrack.Builder()
                    .setAudioAttributes(new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_GAME)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                        .build())
                    .setAudioFormat(new AudioFormat.Builder()
                        .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                        .setSampleRate(clip.sampleRate)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                        .build())
                    .setBufferSizeInBytes(bufSize)
                    .setTransferMode(AudioTrack.MODE_STATIC)
                    .build();
                activeTrack = track;
                track.write(clip.pcm, 0, clip.pcm.length);
                track.setVolume(1.0f);
                track.play();
            } catch (Throwable t) {
                Log.e("KHCOM_VOICE", "AudioTrack voice play failed: " + t);
            }
        });
    }

    public void speakDialogue(int charId, String text) {
        if (!enabled || text == null || text.isEmpty()) return;
        if (!ttsReady || tts == null) return;

        float pitch = 1.0f;
        float rate  = 1.02f;
        switch (charId) {
            case 1: pitch = 1.18f; rate = 1.08f; break; // Sora
            case 2: pitch = 1.48f; rate = 1.18f; break; // Donald
            case 3: pitch = 0.76f; rate = 0.92f; break; // Goofy
            case 4: pitch = 1.32f; rate = 0.92f; break; // Naminé
            case 5: pitch = 0.94f; rate = 1.06f; break; // Axel
            case 6: pitch = 0.88f; rate = 0.98f; break; // Riku
            case 7: pitch = 0.72f; rate = 0.88f; break; // Marluxia / Villains
            case 8: pitch = 1.28f; rate = 1.05f; break; // Pepito Grillo
            default: break;
        }
        try {
            tts.setPitch(pitch);
            tts.setSpeechRate(rate);
            tts.speak(text, TextToSpeech.QUEUE_FLUSH, null, "kh_dlg");
            Log.i("KHCOM_VOICE", "TTS speak [" + charId + "]: " + text);
        } catch (Throwable ignored) {}
    }

    public static void openInstallGoogleTts(Context ctx) {
        try {
            Intent i = new Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=com.google.android.tts"));
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            ctx.startActivity(i);
        } catch (Throwable t) {
            try {
                Intent i = new Intent(Intent.ACTION_VIEW, Uri.parse("https://play.google.com/store/apps/details?id=com.google.android.tts"));
                i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                ctx.startActivity(i);
            } catch (Throwable ignored) {}
        }
    }

    public void release() {
        voiceExec.shutdownNow();
        if (activeTrack != null) {
            try { activeTrack.stop(); activeTrack.release(); } catch (Throwable ignored) {}
            activeTrack = null;
        }
        if (tts != null) {
            try { tts.stop(); tts.shutdown(); } catch (Throwable ignored) {}
            tts = null;
        }
    }
}
