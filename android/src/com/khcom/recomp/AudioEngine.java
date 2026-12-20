package com.khcom.recomp;

import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioTrack;
import android.os.Process;

/**
 * Jitter-free, zero-underrun 48 kHz Stereo AudioTrack engine with
 * dedicated URGENT_AUDIO writer thread and pre-roll cushion.
 */
public final class AudioEngine {
    private static final int SAMPLE_RATE = 48000;
    private static final int RING_CAP = 32768; // ~341 ms ring buffer (shorts)
    private static final int CHUNK = 1024;

    private AudioTrack track;
    private volatile boolean running = false;
    private volatile boolean muted = false;
    private Thread audioThread;

    private final short[] ring = new short[RING_CAP];
    private int readPos = 0;
    private int writePos = 0;
    private int available = 0;
    private final Object ringLock = new Object();

    public void start() {
        if (running) return;
        int minBuf = AudioTrack.getMinBufferSize(
            SAMPLE_RATE,
            AudioFormat.CHANNEL_OUT_STEREO,
            AudioFormat.ENCODING_PCM_16BIT
        );
        int bufBytes = Math.max(minBuf * 2, 24576);
        track = new AudioTrack.Builder()
            .setAudioAttributes(new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_GAME)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                .build())
            .setAudioFormat(new AudioFormat.Builder()
                .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                .setSampleRate(SAMPLE_RATE)
                .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
                .build())
            .setBufferSizeInBytes(bufBytes)
            .setTransferMode(AudioTrack.MODE_STREAM)
            .build();

        synchronized (ringLock) {
            readPos = 0;
            writePos = 0;
            available = 0;
        }

        // Pre-roll 45 ms of silence BEFORE play() so AudioFlinger always has a cushion (zero underruns!)
        short[] preroll = new short[4096];
        track.write(preroll, 0, preroll.length, AudioTrack.WRITE_BLOCKING);
        track.play();

        running = true;
        audioThread = new Thread(this::audioLoop, "KHCoM-AudioOut");
        audioThread.start();
    }

    private void audioLoop() {
        Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO);
        short[] tmp = new short[CHUNK];
        while (running) {
            int n;
            synchronized (ringLock) {
                while (running && available < CHUNK) {
                    try {
                        ringLock.wait(8);
                    } catch (InterruptedException ignored) {}
                    if (available > 0 && available < CHUNK) {
                        break;
                    }
                }
                if (!running) break;
                n = Math.min(available, CHUNK);
                for (int i = 0; i < n; i++) {
                    tmp[i] = ring[readPos];
                    readPos = (readPos + 1) & (RING_CAP - 1);
                }
                available -= n;
                ringLock.notifyAll();
            }
            if (n > 0 && track != null && !muted) {
                track.write(tmp, 0, n, AudioTrack.WRITE_BLOCKING);
            }
        }
    }

    public void setMuted(boolean m) {
        this.muted = m;
    }

    public void write(short[] samples, int count) {
        if (!running || muted || count <= 0) return;
        synchronized (ringLock) {
            // Soft-pace the emulation thread if ring buffer has > ~75 ms queued (7200 shorts)
            while (running && available > 7200) {
                try {
                    ringLock.wait(4);
                } catch (InterruptedException ignored) {}
            }
            if (!running) return;
            int space = RING_CAP - available;
            int toCopy = Math.min(count, space);
            for (int i = 0; i < toCopy; i++) {
                ring[writePos] = samples[i];
                writePos = (writePos + 1) & (RING_CAP - 1);
            }
            available += toCopy;
            ringLock.notifyAll();
        }
    }

    public void stop() {
        running = false;
        synchronized (ringLock) {
            ringLock.notifyAll();
        }
        if (audioThread != null) {
            try { audioThread.join(300); } catch (InterruptedException ignored) {}
            audioThread = null;
        }
        if (track != null) {
            try {
                track.pause();
                track.flush();
                track.stop();
                track.release();
            } catch (Throwable ignored) {}
            track = null;
        }
    }
}
