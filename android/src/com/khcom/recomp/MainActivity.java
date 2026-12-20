package com.khcom.recomp;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Typeface;
import android.hardware.display.DisplayManager;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.util.TypedValue;
import android.view.Display;
import android.view.Gravity;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

public final class MainActivity extends Activity
    implements ControlsOverlayView.Listener, DualScreenPresentation.Callbacks, DisplayManager.DisplayListener {
    private static final String PREFS = "khcom_recomp_prefs";
    private static final int REQ_PICK_ROM = 4041;
    private static final long FRAME_NS = 16_742_706L;

    private FrameLayout rootLayout;
    private GameGLView glView;
    private ControlsOverlayView overlay;
    private View launcherView;
    private View menuOverlayView;
    private AudioEngine audio;
    private SpanishVoiceEngine voiceEngine;
    private DisplayManager displayManager;
    private DualScreenPresentation dualPresentation;
    private boolean forceTopControlsInDual = false;

    private volatile boolean running = false;
    private volatile boolean inGame = false;
    private volatile boolean paused = false;
    private volatile int touchMask = 0;
    private volatile int padMask = 0;
    private volatile int axisMask = 0;
    private volatile int ffMultiplier = 1;

    private int aspectMode = GameGLView.ASPECT_WIDESCREEN;
    private int shaderMode = GameGLView.SHADER_FHD_2DHD;
    private int colorMode  = NativeCore.COLOR_KH_VIBRANT;
    private int audioMode  = NativeCore.AUDIO_ORCHESTRAL_HD;
    private boolean smoothMotion = true;
    private boolean voiceDubEs = true;
    private int cheatFlags = 0;
    private boolean showTelemetry = true;
    private boolean useCustomRom = false;
    private String activeRomTitle = "KINGDOMHEART";
    private String activeRomCode  = "B8CP";
    private int activeMenuTab = 0;

    private Thread emuThread;
    private final Object coreLock = new Object();

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        hideSystemUI();

        SharedPreferences sp = getSharedPreferences(PREFS, MODE_PRIVATE);
        aspectMode    = sp.getInt("aspect", GameGLView.ASPECT_WIDESCREEN);
        shaderMode    = sp.getInt("shader", GameGLView.SHADER_FHD_2DHD) % GameGLView.SHADER_COUNT;
        colorMode     = sp.getInt("colorMode", NativeCore.COLOR_KH_VIBRANT);
        audioMode     = sp.getInt("audioMode", NativeCore.AUDIO_ORCHESTRAL_HD);
        smoothMotion  = sp.getBoolean("smoothMotion", true);
        voiceDubEs    = sp.getBoolean("voiceDubEs", true);
        cheatFlags    = sp.getInt("cheatFlags", 0);
        showTelemetry = sp.getBoolean("telemetry", true);
        useCustomRom  = sp.getBoolean("useCustomRom", false) && customRomFile().exists();
        int opacity   = sp.getInt("opacity", 145);

        rootLayout = new FrameLayout(this);

        glView = new GameGLView(this);
        glView.setAspectMode(aspectMode);
        glView.setShaderMode(shaderMode);
        glView.setSmoothMotion(smoothMotion);
        rootLayout.addView(glView, matchParent());

        overlay = new ControlsOverlayView(this, this);
        overlay.setOpacity(opacity);
        overlay.setVisibility(View.GONE);
        rootLayout.addView(overlay, matchParent());

        setContentView(rootLayout);
        audio = new AudioEngine();
        voiceEngine = new SpanishVoiceEngine(this);
        voiceEngine.setEnabled(voiceDubEs);
        displayManager = (DisplayManager) getSystemService(Context.DISPLAY_SERVICE);
        if (displayManager != null) {
            displayManager.registerDisplayListener(this, null);
        }

        refreshRomMetadata();
        showModernLauncher();
        attachSecondaryDisplayIfPresent();
    }

    @Override
    protected void onDestroy() {
        detachSecondaryDisplay();
        if (voiceEngine != null) voiceEngine.release();
        if (displayManager != null) {
            displayManager.unregisterDisplayListener(this);
        }
        super.onDestroy();
    }

    private void attachSecondaryDisplayIfPresent() {
        if (displayManager == null) return;
        int curId = Display.DEFAULT_DISPLAY;
        try {
            Display cur = getWindowManager().getDefaultDisplay();
            if (cur != null) curId = cur.getDisplayId();
        } catch (Throwable ignored) {}

        Display target = null;
        Display[] pres = displayManager.getDisplays(DisplayManager.DISPLAY_CATEGORY_PRESENTATION);
        if (pres != null) {
            for (Display d : pres) {
                if (d != null && d.getDisplayId() != curId && d.isValid()) {
                    target = d;
                    break;
                }
            }
        }
        if (target == null) {
            Display[] all = displayManager.getDisplays();
            if (all != null) {
                for (Display d : all) {
                    if (d != null && d.getDisplayId() != curId && d.isValid()) {
                        target = d;
                        break;
                    }
                }
            }
        }

        if (target != null) {
            if (dualPresentation != null && dualPresentation.isShowing()
                && dualPresentation.getDisplay() != null
                && dualPresentation.getDisplay().getDisplayId() == target.getDisplayId()) {
                return;
            }
            detachSecondaryDisplay();
            try {
                dualPresentation = new DualScreenPresentation(this, target, this);
                dualPresentation.show();
                overlay.setDualScreenCleanMode(!forceTopControlsInDual);
            } catch (Throwable t) {
                dualPresentation = null;
                overlay.setDualScreenCleanMode(false);
            }
        } else {
            detachSecondaryDisplay();
        }
    }

    private void detachSecondaryDisplay() {
        if (dualPresentation != null) {
            try { dualPresentation.dismiss(); } catch (Throwable ignored) {}
            dualPresentation = null;
        }
        if (overlay != null) {
            overlay.setDualScreenCleanMode(false);
        }
    }

    @Override public void onDisplayAdded(int displayId) { runOnUiThread(this::attachSecondaryDisplayIfPresent); }
    @Override public void onDisplayRemoved(int displayId) { runOnUiThread(this::attachSecondaryDisplayIfPresent); }
    @Override public void onDisplayChanged(int displayId) { runOnUiThread(this::attachSecondaryDisplayIfPresent); }

    private static FrameLayout.LayoutParams matchParent() {
        return new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.MATCH_PARENT
        );
    }

    // ==================== Modern BYOR Launcher UI ====================

    private void showModernLauncher() {
        inGame = false;
        paused = true;
        stopLoop();
        saveSramIfDirty();
        audio.stop();
        overlay.setVisibility(View.GONE);
        closeInGameMenu();

        if (launcherView != null) {
            rootLayout.removeView(launcherView);
        }

        ScrollView scroll = new ScrollView(this);
        scroll.setBackground(ModernUI.bgGradient());
        scroll.setFillViewport(true);

        LinearLayout container = new LinearLayout(this);
        container.setOrientation(LinearLayout.HORIZONTAL);
        container.setGravity(Gravity.CENTER);
        int pad = ModernUI.dp(this, 20);
        container.setPadding(pad, pad, pad, pad);

        // Left Hero Column
        LinearLayout heroCard = new LinearLayout(this);
        heroCard.setOrientation(LinearLayout.VERTICAL);
        heroCard.setBackground(ModernUI.cardBg(this, ModernUI.COL_CARD, ModernUI.COL_STROKE, 18));
        heroCard.setPadding(ModernUI.dp(this, 20), ModernUI.dp(this, 18), ModernUI.dp(this, 20), ModernUI.dp(this, 18));

        TextView badge = new TextView(this);
        badge.setText("ARM64 STATIC RECOMP · HD EDITION");
        badge.setTextColor(ModernUI.COL_CYAN);
        badge.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10);
        badge.setTypeface(Typeface.DEFAULT_BOLD);
        heroCard.addView(badge);

        TextView title = new TextView(this);
        title.setText("KINGDOM HEARTS\nChain of Memories");
        title.setTextColor(ModernUI.COL_GOLD);
        title.setTextSize(TypedValue.COMPLEX_UNIT_SP, 22);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        title.setPadding(0, ModernUI.dp(this, 4), 0, ModernUI.dp(this, 6));
        heroCard.addView(title);

        String romSource = (useCustomRom && customRomFile().exists())
            ? "BYOR Personalizada"
            : (hasBundledRom() ? "ROM Integrada (Multi-5)" : "Modo BYOR — Selecciona tu archivo .gba");
        TextView romInfo = new TextView(this);
        romInfo.setText("ROM activa: " + activeRomTitle + " [" + activeRomCode + "]\nOrigen: " + romSource + " · Guardado SRAM_F_V103");
        romInfo.setTextColor(ModernUI.COL_MUTED);
        romInfo.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        romInfo.setPadding(0, 0, 0, ModernUI.dp(this, 14));
        heroCard.addView(romInfo);

        boolean ready = hasPlayableRom();
        TextView playBtn = ModernUI.makeButton(
            this,
            ready ? "▶  JUGAR AHORA" : "CARGAR TU ROM (.gba) PARA JUGAR",
            ModernUI.COL_GOLD, 0xFF080D1B, 0,
            v -> { if (ready) launchGame(); else openByorPicker(); }
        );
        playBtn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15);
        LinearLayout.LayoutParams playLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        playLp.bottomMargin = ModernUI.dp(this, 10);
        heroCard.addView(playBtn, playLp);

        LinearLayout byorRow = new LinearLayout(this);
        byorRow.setOrientation(LinearLayout.HORIZONTAL);
        TextView pickBtn = ModernUI.makeButton(this, "CARGAR ROM (.gba)", ModernUI.COL_CARD_SUB, ModernUI.COL_CYAN, 0x6663D2FF, v -> openByorPicker());
        LinearLayout.LayoutParams bLp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        byorRow.addView(pickBtn, bLp);

        if (useCustomRom && hasBundledRom()) {
            TextView resetBtn = ModernUI.makeButton(this, "USAR INTEGRADA", ModernUI.COL_CARD_SUB, ModernUI.COL_MUTED, 0x449EB0D6, v -> {
                useCustomRom = false;
                savePrefs();
                refreshRomMetadata();
                showModernLauncher();
            });
            LinearLayout.LayoutParams rLp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            rLp.leftMargin = ModernUI.dp(this, 8);
            byorRow.addView(resetBtn, rLp);
        }
        heroCard.addView(byorRow);

        LinearLayout.LayoutParams leftLp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1.15f);
        leftLp.rightMargin = ModernUI.dp(this, 14);
        container.addView(heroCard, leftLp);

        // Right Quick Config Column
        LinearLayout cfgCard = new LinearLayout(this);
        cfgCard.setOrientation(LinearLayout.VERTICAL);
        cfgCard.setBackground(ModernUI.cardBg(this, ModernUI.COL_CARD, 0x4463D2FF, 18));
        cfgCard.setPadding(ModernUI.dp(this, 16), ModernUI.dp(this, 16), ModernUI.dp(this, 16), ModernUI.dp(this, 12));

        TextView cfgTitle = new TextView(this);
        cfgTitle.setText("REMASTER & AJUSTES RÁPIDOS");
        cfgTitle.setTextColor(ModernUI.COL_GOLD);
        cfgTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        cfgTitle.setTypeface(Typeface.DEFAULT_BOLD);
        cfgTitle.setPadding(0, 0, 0, ModernUI.dp(this, 10));
        cfgCard.addView(cfgTitle);

        cfgCard.addView(ModernUI.makeSettingRow(this, "Shader HD", shaderName(shaderMode), v -> {
            shaderMode = (shaderMode + 1) % GameGLView.SHADER_COUNT;
            glView.setShaderMode(shaderMode);
            savePrefs();
            showModernLauncher();
        }));
        cfgCard.addView(ModernUI.makeSettingRow(this, "Color Remaster", colorName(colorMode), v -> {
            colorMode = (colorMode + 1) % 3;
            savePrefs();
            showModernLauncher();
        }));
        cfgCard.addView(ModernUI.makeSettingRow(this, "Pantalla", aspectName(aspectMode), v -> {
            aspectMode = (aspectMode + 1) % 3;
            glView.setAspectMode(aspectMode);
            savePrefs();
            showModernLauncher();
        }));
        cfgCard.addView(ModernUI.makeSettingRow(this, "Melodías", audioName(audioMode), v -> {
            audioMode = (audioMode + 1) % 4;
            savePrefs();
            showModernLauncher();
        }));

        TextView hint = new TextView(this);
        hint.setText("Mando Bluetooth/USB soportado · Menú y Trucos en caliente con MENU o Atrás");
        hint.setTextColor(ModernUI.COL_MUTED);
        hint.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10);
        hint.setPadding(0, ModernUI.dp(this, 4), 0, 0);
        cfgCard.addView(hint);

        LinearLayout.LayoutParams rightLp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        container.addView(cfgCard, rightLp);

        scroll.addView(container);
        launcherView = scroll;
        rootLayout.addView(launcherView, matchParent());
    }

    private void openByorPicker() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        startActivityForResult(intent, REQ_PICK_ROM);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_PICK_ROM && resultCode == RESULT_OK && data != null && data.getData() != null) {
            importByorRom(data.getData());
        }
    }

    private void importByorRom(Uri uri) {
        try (InputStream is = getContentResolver().openInputStream(uri)) {
            if (is == null) throw new RuntimeException("No stream");
            ByteArrayOutputStream baos = new ByteArrayOutputStream(16 * 1024 * 1024);
            byte[] buf = new byte[65536];
            int n;
            while ((n = is.read(buf)) > 0) baos.write(buf, 0, n);
            byte[] romBytes = baos.toByteArray();
            if (romBytes.length < 0xC0) {
                Toast.makeText(this, "Archivo demasiado pequeño para ser una ROM GBA", Toast.LENGTH_LONG).show();
                return;
            }
            try (FileOutputStream fos = new FileOutputStream(customRomFile())) {
                fos.write(romBytes);
            }
            useCustomRom = true;
            savePrefs();
            refreshRomMetadata();
            Toast.makeText(this, "ROM BYOR cargada: " + activeRomTitle + " [" + activeRomCode + "]", Toast.LENGTH_SHORT).show();
            showModernLauncher();
        } catch (Throwable t) {
            Toast.makeText(this, "No se pudo importar la ROM (.gba)", Toast.LENGTH_LONG).show();
        }
    }

    private boolean hasBundledRom() {
        try (InputStream is = getAssets().open("khcom_eu.gba")) {
            return is != null;
        } catch (Throwable t) {
            return false;
        }
    }

    private boolean hasPlayableRom() {
        return (useCustomRom && customRomFile().exists()) || hasBundledRom();
    }
    private void refreshRomMetadata() {
        if (!hasPlayableRom()) {
            activeRomTitle = "Sin ROM cargada";
            activeRomCode  = "BYOR";
            return;
        }
        byte[] hdr = new byte[0xC0];
        try (InputStream is = (useCustomRom && customRomFile().exists())
            ? new FileInputStream(customRomFile())
            : getAssets().open("khcom_eu.gba")) {
            int n = is.read(hdr);
            if (n >= 0xB0) {
                activeRomTitle = new String(hdr, 0xA0, 12, StandardCharsets.US_ASCII).replace('\0', ' ').trim();
                activeRomCode  = new String(hdr, 0xAC, 4, StandardCharsets.US_ASCII).replace('\0', ' ').trim();
            }
        } catch (Throwable ignored) {}
    }

    private void launchGame() {
        if (!initNativeCore()) {
            Toast.makeText(this, "Error cargando la ROM", Toast.LENGTH_LONG).show();
            return;
        }
        if (launcherView != null) {
            rootLayout.removeView(launcherView);
            launcherView = null;
        }
        overlay.setVisibility(View.VISIBLE);
        inGame = true;
        paused = false;
        audio.start();
        startLoop();
        attachSecondaryDisplayIfPresent();
        hideSystemUI();
    }

    private boolean initNativeCore() {
        try (InputStream is = useCustomRom && customRomFile().exists()
            ? new FileInputStream(customRomFile())
            : getAssets().open("khcom_eu.gba")) {
            ByteArrayOutputStream baos = new ByteArrayOutputStream(32 * 1024 * 1024);
            byte[] buf = new byte[65536];
            int n;
            while ((n = is.read(buf)) > 0) baos.write(buf, 0, n);
            boolean ok = NativeCore.nativeInit(baos.toByteArray());
            if (!ok) return false;
            int dw = getResources().getDisplayMetrics().widthPixels;
            int dh = getResources().getDisplayMetrics().heightPixels;
            float scrAspect = (float) Math.max(dw, dh) / (float) Math.max(1, Math.min(dw, dh));
            NativeCore.nativeSetScreenAspect(Math.round(scrAspect * 1000f));
            NativeCore.nativeSetWidescreen(aspectMode == GameGLView.ASPECT_WIDESCREEN);
            NativeCore.nativeSetColorMode(colorMode);
            NativeCore.nativeSetAudioMode(audioMode);
            NativeCore.nativeSetVoiceDubEnabled(voiceDubEs);
            NativeCore.nativeSetCheatFlags(cheatFlags);
            glView.setAspectMode(aspectMode);
            glView.setShaderMode(shaderMode);
            loadSram();
            return true;
        } catch (Throwable t) {
            t.printStackTrace();
            return false;
        }
    }

    // ==================== Modern Tabbed In-Game Menu ====================

    @Override
    public void onMenuRequested() {
        if (!inGame) return;
        paused = true;
        runOnUiThread(this::showInGameMenu);
    }

    private void closeInGameMenu() {
        if (menuOverlayView != null) {
            rootLayout.removeView(menuOverlayView);
            menuOverlayView = null;
        }
    }

    private void showInGameMenu() {
        closeInGameMenu();

        FrameLayout backdrop = new FrameLayout(this);
        backdrop.setBackgroundColor(0xB8050812);
        backdrop.setClickable(true);

        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setBackground(ModernUI.cardBg(this, ModernUI.COL_CARD, ModernUI.COL_STROKE, 18));
        int p = ModernUI.dp(this, 16);
        panel.setPadding(p, p, p, p);

        // Header
        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        TextView hdrTitle = new TextView(this);
        hdrTitle.setText("KH: CoM RECOMP · MENÚ");
        hdrTitle.setTextColor(ModernUI.COL_GOLD);
        hdrTitle.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15);
        hdrTitle.setTypeface(Typeface.DEFAULT_BOLD);
        header.addView(hdrTitle, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        TextView closeBtn = ModernUI.makeButton(this, "▶ VOLVER", ModernUI.COL_GOLD, 0xFF080D1B, 0, v -> {
            closeInGameMenu();
            paused = false;
            hideSystemUI();
        });
        header.addView(closeBtn);
        panel.addView(header);

        // Tabs
        LinearLayout tabs = new LinearLayout(this);
        tabs.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams tabsLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        tabsLp.topMargin = ModernUI.dp(this, 10);
        tabsLp.bottomMargin = ModernUI.dp(this, 10);

        String[] tabNames = { "PARTIDA", "GRÁFICOS", "AUDIO", "TRUCOS" };
        for (int i = 0; i < tabNames.length; i++) {
            final int idx = i;
            boolean sel = (activeMenuTab == i);
            TextView tb = ModernUI.makeButton(
                this, tabNames[i],
                sel ? 0xFF24355E : ModernUI.COL_CARD_SUB,
                sel ? ModernUI.COL_GOLD : ModernUI.COL_MUTED,
                sel ? ModernUI.COL_GOLD : 0x3363D2FF,
                v -> { activeMenuTab = idx; showInGameMenu(); }
            );
            tb.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            if (i > 0) tlp.leftMargin = ModernUI.dp(this, 6);
            tabs.addView(tb, tlp);
        }
        panel.addView(tabs, tabsLp);

        // Scrollable Tab Content
        ScrollView bodyScroll = new ScrollView(this);
        LinearLayout body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);

        if (activeMenuTab == 0) {
            buildGameTab(body);
        } else if (activeMenuTab == 1) {
            buildGraphicsTab(body);
        } else if (activeMenuTab == 2) {
            buildAudioTab(body);
        } else {
            buildCheatsTab(body);
        }

        bodyScroll.addView(body);
        panel.addView(bodyScroll, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        FrameLayout.LayoutParams panelLp = new FrameLayout.LayoutParams(
            Math.min(ModernUI.dp(this, 560), (int) (getResources().getDisplayMetrics().widthPixels * 0.86f)),
            (int) (getResources().getDisplayMetrics().heightPixels * 0.86f),
            Gravity.CENTER
        );
        backdrop.addView(panel, panelLp);
        menuOverlayView = backdrop;
        rootLayout.addView(menuOverlayView, matchParent());
    }

    private void buildGameTab(LinearLayout body) {
        SimpleDateFormat sdf = new SimpleDateFormat("dd/MM HH:mm", Locale.getDefault());
        for (int slot = 1; slot <= 3; slot++) {
            final int s = slot;
            File f = stateFile(s);
            String meta = f.exists() ? ("Guardado · " + sdf.format(new Date(f.lastModified()))) : "Vacío";

            LinearLayout row = new LinearLayout(this);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setBackground(ModernUI.cardBg(this, ModernUI.COL_CARD_SUB, 0x3363D2FF, 12));
            int p = ModernUI.dp(this, 10);
            row.setPadding(p, p, p, p);

            LinearLayout info = new LinearLayout(this);
            info.setOrientation(LinearLayout.VERTICAL);
            TextView t = new TextView(this);
            t.setText("Save State · Slot " + s);
            t.setTextColor(ModernUI.COL_TEXT);
            t.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
            t.setTypeface(Typeface.DEFAULT_BOLD);
            info.addView(t);
            TextView sub = new TextView(this);
            sub.setText(meta);
            sub.setTextColor(ModernUI.COL_MUTED);
            sub.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            info.addView(sub);
            row.addView(info, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

            TextView saveBtn = ModernUI.makeButton(this, "Guardar", 0xFF233864, ModernUI.COL_GOLD, 0x66F2C96B, v -> {
                saveStateSlot(s);
                showInGameMenu();
            });
            row.addView(saveBtn);

            TextView loadBtn = ModernUI.makeButton(this, "Cargar", 0xFF1D3B4F, ModernUI.COL_CYAN, 0x6663D2FF, v -> {
                loadStateSlot(s);
                closeInGameMenu();
                paused = false;
                hideSystemUI();
            });
            LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            llp.leftMargin = ModernUI.dp(this, 8);
            row.addView(loadBtn, llp);

            LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            rlp.bottomMargin = ModernUI.dp(this, 8);
            body.addView(row, rlp);
        }

        TextView homeBtn = ModernUI.makeButton(this, "VOLVER AL INICIO / CAMBIAR ROM (BYOR)", 0xFF3A1F2E, 0xFFFF9DB5, 0x66FF9DB5, v -> showModernLauncher());
        LinearLayout.LayoutParams hlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        hlp.topMargin = ModernUI.dp(this, 6);
        body.addView(homeBtn, hlp);
    }

    private void buildGraphicsTab(LinearLayout body) {
        body.addView(ModernUI.makeSettingRow(this, "Shader OpenGL ES", shaderName(shaderMode), v -> {
            shaderMode = (shaderMode + 1) % GameGLView.SHADER_COUNT;
            glView.setShaderMode(shaderMode);
            savePrefs();
            showInGameMenu();
        }));
        body.addView(ModernUI.makeSettingRow(this, "Remaster de Color", colorName(colorMode), v -> {
            colorMode = (colorMode + 1) % 3;
            synchronized (coreLock) { NativeCore.nativeSetColorMode(colorMode); }
            savePrefs();
            showInGameMenu();
        }));
        body.addView(ModernUI.makeSettingRow(this, "Relación de Aspecto", aspectName(aspectMode), v -> {
            aspectMode = (aspectMode + 1) % 3;
            synchronized (coreLock) { NativeCore.nativeSetWidescreen(aspectMode == GameGLView.ASPECT_WIDESCREEN); }
            glView.setAspectMode(aspectMode);
            savePrefs();
            showInGameMenu();
        }));
        body.addView(ModernUI.makeSettingRow(this, "Fluidez Ultra (60Hz Lock)", smoothMotion ? "ON (Suavizado)" : "OFF (Nativa)", v -> {
            smoothMotion = !smoothMotion;
            glView.setSmoothMotion(smoothMotion);
            savePrefs();
            showInGameMenu();
        }));
        body.addView(ModernUI.makeSettingRow(this, "Opacidad Controles", Math.round(overlay.getOpacity() * 100f / 255f) + "%", v -> {
            int nextOp = overlay.getOpacity() + 45;
            if (nextOp > 220) nextOp = 75;
            overlay.setOpacity(nextOp);
            savePrefs();
            showInGameMenu();
        }));
        body.addView(ModernUI.makeSettingRow(this, "HUD Telemetría Recomp", showTelemetry ? "ON" : "OFF", v -> {
            showTelemetry = !showTelemetry;
            overlay.setTelemetry("", showTelemetry);
            savePrefs();
            showInGameMenu();
        }));
    }

    private void buildAudioTab(LinearLayout body) {
        body.addView(ModernUI.makeSettingRow(this, "Perfil de Melodías", audioName(audioMode), v -> {
            audioMode = (audioMode + 1) % 4;
            synchronized (coreLock) { NativeCore.nativeSetAudioMode(audioMode); }
            savePrefs();
            showInGameMenu();
        }));
        body.addView(ModernUI.makeCheatToggleRow(this, "Doblaje Español (es-ES)", "Voces de combate y personajes estilo KH2",
            voiceDubEs, v -> {
                voiceDubEs = !voiceDubEs;
                voiceEngine.setEnabled(voiceDubEs);
                synchronized (coreLock) { NativeCore.nativeSetVoiceDubEnabled(voiceDubEs); }
                savePrefs();
                showInGameMenu();
            }));
        TextView desc = new TextView(this);
        desc.setText("• Orquestal HD: Interpolación cúbica Hermite + EQ 3 bandas + ensanchamiento estéreo + reverb de sala de conciertos.\n• Doblaje es-ES: Pack offline integrado de Sora, Donald, Goofy, Riku, Axel, Naminé y Marluxia.");
        desc.setTextColor(ModernUI.COL_MUTED);
        desc.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        desc.setPadding(ModernUI.dp(this, 6), ModernUI.dp(this, 4), ModernUI.dp(this, 6), 0);
        body.addView(desc);
    }

    private void buildCheatsTab(LinearLayout body) {
        body.addView(ModernUI.makeCheatToggleRow(this, "HP Infinito (Smart Guard)", "Congela la vida de Sora al máximo en combate",
            (cheatFlags & NativeCore.CHEAT_INF_HP) != 0, v -> toggleCheat(NativeCore.CHEAT_INF_HP)));
        body.addView(ModernUI.makeCheatToggleRow(this, "Puntos Moogle Máximos (99,999)", "Compra sobres de cartas sin límite en salas Moogle",
            (cheatFlags & NativeCore.CHEAT_MAX_MOOGLE) != 0, v -> toggleCheat(NativeCore.CHEAT_MAX_MOOGLE)));
        body.addView(ModernUI.makeCheatToggleRow(this, "CP de Baraja al Máximo (1,625)", "Construye cualquier mazo de cartas al instante",
            (cheatFlags & NativeCore.CHEAT_MAX_CP) != 0, v -> toggleCheat(NativeCore.CHEAT_MAX_CP)));
        body.addView(ModernUI.makeCheatToggleRow(this, "EXP Boost Rápido", "Acelera la subida de nivel en caliente",
            (cheatFlags & NativeCore.CHEAT_FAST_EXP) != 0, v -> toggleCheat(NativeCore.CHEAT_FAST_EXP)));

        // Raw / CodeBreaker live injector
        LinearLayout rawBox = new LinearLayout(this);
        rawBox.setOrientation(LinearLayout.HORIZONTAL);
        rawBox.setGravity(Gravity.CENTER_VERTICAL);
        rawBox.setBackground(ModernUI.cardBg(this, ModernUI.COL_CARD_SUB, 0x44F2C96B, 12));
        rawBox.setPadding(ModernUI.dp(this, 10), ModernUI.dp(this, 6), ModernUI.dp(this, 10), ModernUI.dp(this, 6));

        EditText codeInput = new EditText(this);
        codeInput.setHint("Código Raw/CB (ej: 82039C20 03E7)");
        codeInput.setHintTextColor(ModernUI.COL_MUTED);
        codeInput.setTextColor(ModernUI.COL_TEXT);
        codeInput.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        codeInput.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS);
        codeInput.setBackground(null);
        rawBox.addView(codeInput, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        TextView addBtn = ModernUI.makeButton(this, "AÑADIR", ModernUI.COL_GOLD, 0xFF080D1B, 0, v -> {
            String txt = codeInput.getText().toString().trim();
            boolean ok;
            synchronized (coreLock) {
                ok = NativeCore.nativeAddRawCheat(txt.getBytes(StandardCharsets.UTF_8));
            }
            Toast.makeText(this, ok ? "Código activado en caliente" : "Formato inválido (usa 02xxxxxx yyyy)", Toast.LENGTH_SHORT).show();
            if (ok) showInGameMenu();
        });
        rawBox.addView(addBtn);

        int rawCount = NativeCore.nativeGetRawCheatCount();
        if (rawCount > 0) {
            TextView clrBtn = ModernUI.makeButton(this, "LIMPIAR (" + rawCount + ")", 0xFF3A1F2E, 0xFFFF9DB5, 0, v -> {
                synchronized (coreLock) { NativeCore.nativeClearRawCheats(); }
                showInGameMenu();
            });
            LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            clp.leftMargin = ModernUI.dp(this, 6);
            rawBox.addView(clrBtn, clp);
        }

        body.addView(rawBox);
    }

    private void toggleCheat(int bit) {
        cheatFlags ^= bit;
        synchronized (coreLock) {
            NativeCore.nativeSetCheatFlags(cheatFlags);
        }
        savePrefs();
        showInGameMenu();
    }

    private static String shaderName(int m) {
        switch (m) {
            case GameGLView.SHADER_FHD_2DHD:    return "FHD 2D-HD (2.5D+Bloom)";
            case GameGLView.SHADER_FHD_VECTOR:  return "FHD 2D Vector (Nítido)";
            case GameGLView.SHADER_DOTMATRIX:   return "Dot-Matrix GBA Color";
            case GameGLView.SHADER_SHARP_PIXEL: return "Sharp Pixel HD";
            case GameGLView.SHADER_LCD_GRID:    return "LCD 3x Retro";
            case GameGLView.SHADER_CRT:         return "CRT Scanlines";
            default:                            return "Suave Bilineal";
        }
    }

    private static String colorName(int m) {
        switch (m) {
            case NativeCore.COLOR_KH_VIBRANT: return "KH Vibrant HD";
            case NativeCore.COLOR_GBA_LCD:    return "GBA SP Clásico";
            default:                          return "Original";
        }
    }

    private static String aspectName(int m) {
        switch (m) {
            case GameGLView.ASPECT_WIDESCREEN: return "16:9 Widescreen";
            case GameGLView.ASPECT_FILL:       return "Pantalla Completa";
            default:                           return "3:2 Original";
        }
    }

    private static String audioName(int m) {
        switch (m) {
            case NativeCore.AUDIO_ORCHESTRAL_HD: return "Sinfónico Melódico (KH HD)";
            case NativeCore.AUDIO_PIANO_STRINGS: return "Piano & Cuerdas (Íntimo)";
            case NativeCore.AUDIO_STUDIO_CRISP:  return "Estudio Claro";
            default:                             return "GBA Original";
        }
    }

    // ==================== Lifecycle & Core Loop ====================

    private void hideSystemUI() {
        View decor = getWindow().getDecorView();
        decor.setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                | View.SYSTEM_UI_FLAG_FULLSCREEN
                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
        );
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            hideSystemUI();
            attachSecondaryDisplayIfPresent();
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        glView.onResume();
        attachSecondaryDisplayIfPresent();
        if (inGame) {
            audio.start();
            startLoop();
        }
    }

    @Override
    protected void onPause() {
        stopLoop();
        saveSramIfDirty();
        audio.stop();
        glView.onPause();
        super.onPause();
    }

    private void startLoop() {
        if (running) return;
        running = true;
        emuThread = new Thread(this::runGameLoop, "KHCoM-Recomp-Loop");
        emuThread.setPriority(Thread.MAX_PRIORITY);
        emuThread.start();
    }

    private void stopLoop() {
        running = false;
        if (emuThread != null) {
            try { emuThread.join(500); } catch (InterruptedException ignored) {}
            emuThread = null;
        }
    }

    private void runGameLoop() {
        int[] videoBuf = new int[288 * 160];
        short[] audioBuf = new short[4096];
        long nextFrameNs = System.nanoTime();
        long fpsStartNs = nextFrameNs;
        int fpsFrames = 0;
        int sramTick = 0;

        while (running) {
            if (paused) {
                try { Thread.sleep(25); } catch (InterruptedException ignored) {}
                nextFrameNs = System.nanoTime();
                continue;
            }

            int steps = ffMultiplier;
            int audioCount = 0;
            int width;
            int voiceEvent;
            byte[] dialoguePacket;

            synchronized (coreLock) {
                NativeCore.nativeSetKeys(touchMask | padMask | axisMask);
                for (int s = 0; s < steps; s++) {
                    audioCount = NativeCore.nativeRunFrame(videoBuf, audioBuf);
                }
                width = NativeCore.nativeGetFrameWidth();
                voiceEvent = NativeCore.nativePollVoiceEvent();
                dialoguePacket = NativeCore.nativePollDialogue();
            }

            if (voiceEvent > 0 && voiceEngine != null) {
                voiceEngine.playEvent(voiceEvent);
            }
            if (dialoguePacket != null && dialoguePacket.length > 1 && voiceEngine != null) {
                int charId = dialoguePacket[0] & 0xFF;
                String dlg = new String(dialoguePacket, 1, dialoguePacket.length - 1, StandardCharsets.UTF_8);
                voiceEngine.speakDialogue(charId, dlg);
            }

            glView.submitFrame(videoBuf, width, 160);
            boolean pacedByAudio = (audioCount > 0 && steps == 1);
            if (pacedByAudio) {
                audio.write(audioBuf, audioCount);
                nextFrameNs = System.nanoTime();
            }

            fpsFrames++;
            sramTick++;
            if (sramTick >= 180) {
                sramTick = 0;
                saveSramIfDirty();
            }

            long now = System.nanoTime();
            if (now - fpsStartNs >= 1_000_000_000L) {
                int fps = Math.round(fpsFrames * 1_000_000_000f / (now - fpsStartNs));
                int aotFns = NativeCore.nativeGetRecompStats(0);
                String modeTag = (aspectMode == GameGLView.ASPECT_WIDESCREEN) ? "16:9" : "3:2";
                String cheatTag = (cheatFlags != 0 || NativeCore.nativeGetRawCheatCount() > 0) ? " · CHEATS" : "";
                String tel = "KH:CoM HD · " + fps + " FPS · " + aotFns + " AOT · " + modeTag + cheatTag;
                overlay.setTelemetry(tel, showTelemetry);
                if (dualPresentation != null) {
                    dualPresentation.updateTelemetry(tel);
                }
                fpsFrames = 0;
                fpsStartNs = now;
            }

            if (!pacedByAudio) {
                nextFrameNs += FRAME_NS;
                long sleepNs = nextFrameNs - System.nanoTime();
                if (sleepNs > 1_000_000L) {
                    try {
                        Thread.sleep(sleepNs / 1_000_000L, (int) (sleepNs % 1_000_000L));
                    } catch (InterruptedException ignored) {}
                } else if (sleepNs < -FRAME_NS * 4) {
                    nextFrameNs = System.nanoTime();
                }
            }
        }
    }

    @Override
    public void onTouchKeysChanged(int mask) {
        touchMask = mask;
    }

    @Override
    public void onFastForwardToggle() {
        ffMultiplier = (ffMultiplier == 1) ? 2 : (ffMultiplier == 2 ? 3 : 1);
        overlay.setFastForwardMultiplier(ffMultiplier);
    }

    private void savePrefs() {
        getSharedPreferences(PREFS, MODE_PRIVATE).edit()
            .putInt("aspect", aspectMode)
            .putInt("shader", shaderMode)
            .putInt("colorMode", colorMode)
            .putInt("audioMode", audioMode)
            .putBoolean("smoothMotion", smoothMotion)
            .putBoolean("voiceDubEs", voiceDubEs)
            .putInt("cheatFlags", cheatFlags)
            .putBoolean("telemetry", showTelemetry)
            .putBoolean("useCustomRom", useCustomRom)
            .putInt("opacity", overlay.getOpacity())
            .apply();
    }

    // ==================== Files (BYOR, SRAM, Save States) ====================

    private File customRomFile() {
        return new File(getFilesDir(), "custom_byor.gba");
    }

    private File sramFile() {
        return new File(getFilesDir(), "khcom_" + activeRomCode + ".sav");
    }

    private File stateFile(int slot) {
        return new File(getFilesDir(), "khcom_" + activeRomCode + "_slot" + slot + ".kst");
    }

    private void loadSram() {
        File f = sramFile();
        if (!f.exists()) return;
        try (FileInputStream fis = new FileInputStream(f)) {
            byte[] data = new byte[(int) f.length()];
            if (fis.read(data) > 0) NativeCore.nativeLoadSram(data);
        } catch (Throwable ignored) {}
    }

    private void saveSramIfDirty() {
        if (!inGame) return;
        byte[] data;
        synchronized (coreLock) {
            data = NativeCore.nativeSaveSramIfDirty();
        }
        if (data == null) return;
        try (FileOutputStream fos = new FileOutputStream(sramFile())) {
            fos.write(data);
        } catch (Throwable ignored) {}
    }

    private void saveStateSlot(int slot) {
        byte[] data;
        synchronized (coreLock) { data = NativeCore.nativeSaveState(); }
        if (data == null) return;
        try (FileOutputStream fos = new FileOutputStream(stateFile(slot))) {
            fos.write(data);
            Toast.makeText(this, "Estado guardado (Slot " + slot + ")", Toast.LENGTH_SHORT).show();
        } catch (Throwable t) {
            Toast.makeText(this, "Error guardando estado", Toast.LENGTH_SHORT).show();
        }
    }

    private void loadStateSlot(int slot) {
        File f = stateFile(slot);
        if (!f.exists()) {
            Toast.makeText(this, "Slot " + slot + " vacío", Toast.LENGTH_SHORT).show();
            return;
        }
        try (FileInputStream fis = new FileInputStream(f)) {
            byte[] data = new byte[(int) f.length()];
            int read = fis.read(data);
            boolean ok = false;
            if (read == data.length) {
                synchronized (coreLock) { ok = NativeCore.nativeLoadState(data); }
            }
            Toast.makeText(this, ok ? ("Estado cargado (Slot " + slot + ")") : "Estado corrupto", Toast.LENGTH_SHORT).show();
        } catch (Throwable t) {
            Toast.makeText(this, "Error cargando estado", Toast.LENGTH_SHORT).show();
        }
    }

    // ==================== DualScreenPresentation.Callbacks ====================

    @Override public void onDualSaveState(int slot) { runOnUiThread(() -> saveStateSlot(slot)); }
    @Override public void onDualLoadState(int slot) { runOnUiThread(() -> loadStateSlot(slot)); }
    @Override public void onDualCycleShader() {
        shaderMode = (shaderMode + 1) % GameGLView.SHADER_COUNT;
        glView.setShaderMode(shaderMode);
        savePrefs();
    }
    @Override public void onDualCycleColor() {
        colorMode = (colorMode + 1) % 3;
        synchronized (coreLock) { NativeCore.nativeSetColorMode(colorMode); }
        savePrefs();
    }
    @Override public void onDualCycleAspect() {
        aspectMode = (aspectMode + 1) % 3;
        synchronized (coreLock) { NativeCore.nativeSetWidescreen(aspectMode == GameGLView.ASPECT_WIDESCREEN); }
        glView.setAspectMode(aspectMode);
        savePrefs();
    }
    @Override public void onDualCycleAudio() {
        audioMode = (audioMode + 1) % 4;
        synchronized (coreLock) { NativeCore.nativeSetAudioMode(audioMode); }
        savePrefs();
    }
    @Override public void onDualToggleVoiceDub() {
        voiceDubEs = !voiceDubEs;
        if (voiceEngine != null) voiceEngine.setEnabled(voiceDubEs);
        synchronized (coreLock) { NativeCore.nativeSetVoiceDubEnabled(voiceDubEs); }
        savePrefs();
    }
    @Override public void onDualPreviewVoice(int eventId) {
        if (voiceEngine != null) voiceEngine.previewClip(eventId);
    }
    @Override public boolean isDualVoiceDubEnabled() { return voiceDubEs; }
    @Override public boolean isDualNeuralTtsReady() { return voiceEngine != null && voiceEngine.isNeuralTtsReady(); }
    @Override public void onDualInstallTts() { SpanishVoiceEngine.openInstallGoogleTts(this); }
    @Override public void onDualCycleFF() { onFastForwardToggle(); }
    @Override public void onDualToggleCheat(int bit) {
        cheatFlags ^= bit;
        synchronized (coreLock) { NativeCore.nativeSetCheatFlags(cheatFlags); }
        savePrefs();
    }
    @Override public boolean onDualAddRawCheat(String code) {
        synchronized (coreLock) { return NativeCore.nativeAddRawCheat(code.getBytes(StandardCharsets.UTF_8)); }
    }
    @Override public void onDualClearRawCheats() {
        synchronized (coreLock) { NativeCore.nativeClearRawCheats(); }
    }
    @Override public void onDualOpenLauncher() { runOnUiThread(this::showModernLauncher); }
    @Override public void onDualToggleSmoothMotion() {
        smoothMotion = !smoothMotion;
        glView.setSmoothMotion(smoothMotion);
        savePrefs();
    }
    @Override public boolean isDualSmoothMotionEnabled() { return smoothMotion; }
    @Override public void onDualToggleTopControls() {
        forceTopControlsInDual = !forceTopControlsInDual;
        overlay.setDualScreenCleanMode(!forceTopControlsInDual);
    }
    @Override public String getDualShaderName() { return shaderName(shaderMode); }
    @Override public String getDualColorName() { return colorName(colorMode); }
    @Override public String getDualAspectName() { return aspectName(aspectMode); }
    @Override public String getDualAudioName() { return audioName(audioMode); }
    @Override public int getDualFF() { return ffMultiplier; }
    @Override public int getDualCheatFlags() { return cheatFlags; }
    @Override public int getDualRawCheatCount() { return NativeCore.nativeGetRawCheatCount(); }
    @Override public boolean isTopControlsVisible() { return forceTopControlsInDual; }
    @Override public String getDualRomLabel() { return activeRomTitle + " [" + activeRomCode + "]"; }

    // ==================== Gamepad & Keyboard ====================

    private static int mapKeyCode(int keyCode) {
        switch (keyCode) {
            case KeyEvent.KEYCODE_BUTTON_A:
            case KeyEvent.KEYCODE_BUTTON_X:
            case KeyEvent.KEYCODE_J:
            case KeyEvent.KEYCODE_K:
                return NativeCore.KEY_A;
            case KeyEvent.KEYCODE_BUTTON_B:
            case KeyEvent.KEYCODE_BUTTON_Y:
            case KeyEvent.KEYCODE_Z:
            case KeyEvent.KEYCODE_X:
                return NativeCore.KEY_B;
            case KeyEvent.KEYCODE_BUTTON_L1:
            case KeyEvent.KEYCODE_Q:
                return NativeCore.KEY_L;
            case KeyEvent.KEYCODE_BUTTON_R1:
            case KeyEvent.KEYCODE_E:
                return NativeCore.KEY_R;
            case KeyEvent.KEYCODE_BUTTON_START:
            case KeyEvent.KEYCODE_ENTER:
                return NativeCore.KEY_START;
            case KeyEvent.KEYCODE_BUTTON_SELECT:
            case KeyEvent.KEYCODE_DEL:
                return NativeCore.KEY_SELECT;
            case KeyEvent.KEYCODE_DPAD_UP:
            case KeyEvent.KEYCODE_W:
                return NativeCore.KEY_UP;
            case KeyEvent.KEYCODE_DPAD_DOWN:
            case KeyEvent.KEYCODE_S:
                return NativeCore.KEY_DOWN;
            case KeyEvent.KEYCODE_DPAD_LEFT:
            case KeyEvent.KEYCODE_A:
                return NativeCore.KEY_LEFT;
            case KeyEvent.KEYCODE_DPAD_RIGHT:
            case KeyEvent.KEYCODE_D:
                return NativeCore.KEY_RIGHT;
            default:
                return 0;
        }
    }

    private boolean l3Held = false;
    private boolean r3Held = false;

    private void toggleInGameMenu() {
        if (menuOverlayView != null) {
            closeInGameMenu();
            paused = false;
            hideSystemUI();
        } else {
            onMenuRequested();
        }
    }

    @Override
    public boolean onKeyDown(int keyCode, KeyEvent event) {
        if (!inGame) return super.onKeyDown(keyCode, event);
        if (keyCode == KeyEvent.KEYCODE_BACK || keyCode == KeyEvent.KEYCODE_BUTTON_MODE) {
            toggleInGameMenu();
            return true;
        }
        if (keyCode == KeyEvent.KEYCODE_BUTTON_THUMBL) {
            l3Held = true;
            if (r3Held && event.getRepeatCount() == 0) { toggleInGameMenu(); return true; }
        }
        if (keyCode == KeyEvent.KEYCODE_BUTTON_THUMBR) {
            r3Held = true;
            if (l3Held && event.getRepeatCount() == 0) { toggleInGameMenu(); return true; }
        }
        if (keyCode == KeyEvent.KEYCODE_BUTTON_L2 || keyCode == KeyEvent.KEYCODE_BUTTON_R2) {
            if (event.getRepeatCount() == 0) {
                onFastForwardToggle();
                Toast.makeText(this, "Velocidad: " + ffMultiplier + "x", Toast.LENGTH_SHORT).show();
            }
            return true;
        }

        // Single-Screen Handheld Hotkey Combos (hold SELECT + button)
        if ((padMask & NativeCore.KEY_SELECT) != 0 && event.getRepeatCount() == 0) {
            switch (keyCode) {
                case KeyEvent.KEYCODE_BUTTON_START:
                    padMask &= ~NativeCore.KEY_SELECT;
                    toggleInGameMenu();
                    return true;
                case KeyEvent.KEYCODE_BUTTON_R1:
                    padMask &= ~NativeCore.KEY_SELECT;
                    saveStateSlot(1);
                    return true;
                case KeyEvent.KEYCODE_BUTTON_L1:
                    padMask &= ~NativeCore.KEY_SELECT;
                    loadStateSlot(1);
                    return true;
                case KeyEvent.KEYCODE_BUTTON_X:
                    padMask &= ~NativeCore.KEY_SELECT;
                    onDualCycleShader();
                    Toast.makeText(this, "Shader: " + shaderName(shaderMode), Toast.LENGTH_SHORT).show();
                    return true;
                case KeyEvent.KEYCODE_BUTTON_B:
                    padMask &= ~NativeCore.KEY_SELECT;
                    onDualCycleAudio();
                    Toast.makeText(this, "Melodías: " + audioName(audioMode), Toast.LENGTH_SHORT).show();
                    return true;
                case KeyEvent.KEYCODE_BUTTON_A:
                    padMask &= ~NativeCore.KEY_SELECT;
                    onDualCycleAspect();
                    Toast.makeText(this, "Pantalla: " + aspectName(aspectMode), Toast.LENGTH_SHORT).show();
                    return true;
                case KeyEvent.KEYCODE_BUTTON_Y:
                    padMask &= ~NativeCore.KEY_SELECT;
                    onFastForwardToggle();
                    Toast.makeText(this, "Velocidad: " + ffMultiplier + "x", Toast.LENGTH_SHORT).show();
                    return true;
            }
        }

        int bit = mapKeyCode(keyCode);
        if (bit != 0) {
            padMask |= bit;
            overlay.setTouchVisible(false);
            return true;
        }
        return super.onKeyDown(keyCode, event);
    }

    @Override
    public boolean onKeyUp(int keyCode, KeyEvent event) {
        if (keyCode == KeyEvent.KEYCODE_BUTTON_THUMBL) l3Held = false;
        if (keyCode == KeyEvent.KEYCODE_BUTTON_THUMBR) r3Held = false;
        if (!inGame) return super.onKeyUp(keyCode, event);
        int bit = mapKeyCode(keyCode);
        if (bit != 0) {
            padMask &= ~bit;
            return true;
        }
        return super.onKeyUp(keyCode, event);
    }

    @Override
    public boolean onGenericMotionEvent(MotionEvent event) {
        if (inGame && (event.getSource() & InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK
            && event.getAction() == MotionEvent.ACTION_MOVE) {
            float x = event.getAxisValue(MotionEvent.AXIS_X);
            float y = event.getAxisValue(MotionEvent.AXIS_Y);
            float hx = event.getAxisValue(MotionEvent.AXIS_HAT_X);
            float hy = event.getAxisValue(MotionEvent.AXIS_HAT_Y);

            int m = 0;
            if (x < -0.45f || hx < -0.5f) m |= NativeCore.KEY_LEFT;
            if (x >  0.45f || hx >  0.5f) m |= NativeCore.KEY_RIGHT;
            if (y < -0.45f || hy < -0.5f) m |= NativeCore.KEY_UP;
            if (y >  0.45f || hy >  0.5f) m |= NativeCore.KEY_DOWN;
            axisMask = m;
            if (m != 0) overlay.setTouchVisible(false);
            return true;
        }
        return super.onGenericMotionEvent(event);
    }
}
