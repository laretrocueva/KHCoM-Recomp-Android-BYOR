package com.khcom.recomp;

import android.app.Presentation;
import android.content.Context;
import android.graphics.Typeface;
import android.os.Bundle;
import android.text.InputType;
import android.util.TypedValue;
import android.view.Display;
import android.view.Gravity;
import android.view.View;
import android.view.WindowManager;
import android.widget.EditText;
import android.widget.GridLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

/**
 * Native Secondary Display Companion for Dual-Screen Android Handhelds
 * (AYN Thor 3.92" bottom AMOLED / Anbernic RG DDS 4.0" bottom IPS + stylus).
 *
 * Runs live without pausing the top screen game:
 *  - Tab 0: MAPA (Castle Oblivion interactive room grid + Map Card reference)
 *  - Tab 1: NAIPES (KH:CoM Sleights / Naipes Truco combat combinations)
 *  - Tab 2: AJUSTES (1-tap Save/Load, Shaders, Aspect, Color, Audio, FF, BYOR)
 *  - Tab 3: TRUCOS (Hot-toggleable cheats + live CodeBreaker/Raw injector)
 */
public final class DualScreenPresentation extends Presentation {
    public interface Callbacks {
        void onDualSaveState(int slot);
        void onDualLoadState(int slot);
        void onDualCycleShader();
        void onDualCycleColor();
        void onDualCycleAspect();
        void onDualCycleAudio();
        void onDualToggleVoiceDub();
        void onDualPreviewVoice(int eventId);
        void onDualInstallTts();
        void onDualCycleFF();
        void onDualToggleCheat(int bit);
        boolean onDualAddRawCheat(String code);
        void onDualClearRawCheats();
        void onDualOpenLauncher();
        void onDualToggleSmoothMotion();
        void onDualToggleTopControls();

        String getDualShaderName();
        String getDualColorName();
        String getDualAspectName();
        String getDualAudioName();
        boolean isDualVoiceDubEnabled();
        boolean isDualNeuralTtsReady();
        int getDualFF();
        int getDualCheatFlags();
        int getDualRawCheatCount();
        boolean isDualSmoothMotionEnabled();
        boolean isTopControlsVisible();
        String getDualRomLabel();
    }

    private final Callbacks cb;
    private int activeTab = 0;
    private int selectedFloor = 0;

    // 5x5 interactive Castle Oblivion room grid: 0=empty, 1=visited, 2=save, 3=moogle, 4=boss
    private final int[] roomGrid = new int[25];

    private LinearLayout root;
    private LinearLayout tabBar;
    private LinearLayout contentArea;
    private TextView footerStatus;

    private static final String[] FLOORS = {
        "P1 · Ciudad de Paso",
        "P2 · País de las Maravillas",
        "P3 · Coliseo del Olimpo",
        "P4 · Monstruo",
        "P5 · Agrabah",
        "P6 · Ciudad de Halloween",
        "P7 · Atlántica",
        "P8 · País de Nunca Jamás",
        "P9 · Bastión Hueco",
        "P10 · Bosque de los 100 Acres",
        "P11 · Villa Crepúsculo",
        "P12 · Islas del Destino",
        "P13 · Castillo del Olvido"
    };

    private static final String[][] SLEIGHTS = {
        { "Hoja Veloz (Sonic Blade)", "3 Ataques (distintos) · Suma 20–23", "Estocadas rápidas en cadena con triángulo/A" },
        { "Ars Arcanum", "3 Ataques · Suma 1–6", "Combo letal de 7+ golpes contra jefes" },
        { "Lethal Frame (Tiempo Letal)", "Paro + Ataque + Ataque", "Congela al jefe y descarga daño masivo" },
        { "Tiro Mortífero (Strike Raid)", "3 Ataques · Suma 24–26", "Lanza la Llave Espada y aturde enemigos" },
        { "Ragnarok", "3 Ataques · Suma 7–9", "Salto + rayos guiados de luz" },
        { "Tornado", "Aero + Gravedad + Invocación/Ataque", "Arrastra y daña a todos los enemigos en sala" },
        { "Megafulgor (Mega Flare)", "Mushu + Piro + Piro", "Limpia salas enteras de Sincorazón al instante" },
        { "Cura++ (Curaga)", "Cura + Cura + Cura", "Restaura casi toda la barra de HP" },
        { "Piro++ / Hielo++ / Electro++", "3 Magias iguales (Piro/Hielo/Electro)", "Hechizo elemental de nivel máximo" },
        { "Omnilátigo (Omni-Slash)", "Cloud + Cloud + Cloud", "Invocación de Cloud con tajos imparables" },
        { "Juicio Final (Trinity Limit)", "Donald + Goofy + Ataque", "Ataque en trío que barre toda la pantalla" }
    };

    public DualScreenPresentation(Context outerContext, Display display, Callbacks cb) {
        super(outerContext, display);
        this.cb = cb;
        roomGrid[12] = 2; // Center starting save/entry room
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        if (getWindow() != null) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        }

        Context ctx = getContext();
        root = new LinearLayout(ctx);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackground(ModernUI.bgGradient());
        int p = ModernUI.dp(ctx, 10);
        root.setPadding(p, p, p, p);

        // Top Title + Tab Bar
        TextView hdr = new TextView(ctx);
        hdr.setText("KINGDOM HEARTS: CoM · PANTALLA TÁCTIL");
        hdr.setTextColor(ModernUI.COL_GOLD);
        hdr.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        hdr.setTypeface(Typeface.DEFAULT_BOLD);
        hdr.setGravity(Gravity.CENTER);
        hdr.setPadding(0, 0, 0, ModernUI.dp(ctx, 6));
        root.addView(hdr);

        tabBar = new LinearLayout(ctx);
        tabBar.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams tblp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        tblp.bottomMargin = ModernUI.dp(ctx, 8);
        root.addView(tabBar, tblp);

        ScrollView scroll = new ScrollView(ctx);
        contentArea = new LinearLayout(ctx);
        contentArea.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(contentArea);
        root.addView(scroll, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        // Live Telemetry Footer
        footerStatus = new TextView(ctx);
        footerStatus.setText("Dual Screen Activo · " + cb.getDualRomLabel());
        footerStatus.setTextColor(ModernUI.COL_CYAN);
        footerStatus.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10);
        footerStatus.setTypeface(Typeface.DEFAULT_BOLD);
        footerStatus.setGravity(Gravity.CENTER);
        footerStatus.setBackground(ModernUI.cardBg(ctx, 0xCC0D152B, 0x4463D2FF, 8));
        footerStatus.setPadding(ModernUI.dp(ctx, 8), ModernUI.dp(ctx, 5), ModernUI.dp(ctx, 8), ModernUI.dp(ctx, 5));
        LinearLayout.LayoutParams flp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        flp.topMargin = ModernUI.dp(ctx, 6);
        root.addView(footerStatus, flp);

        setContentView(root);
        rebuildUI();
    }

    public void updateTelemetry(String text) {
        if (footerStatus != null) {
            footerStatus.post(() -> footerStatus.setText(text));
        }
    }

    public void refresh() {
        if (root != null) {
            root.post(this::rebuildUI);
        }
    }

    private void rebuildUI() {
        Context ctx = getContext();
        tabBar.removeAllViews();
        contentArea.removeAllViews();

        String[] names = { "MAPA", "NAIPES", "AJUSTES", "TRUCOS" };
        for (int i = 0; i < names.length; i++) {
            final int idx = i;
            boolean sel = (activeTab == i);
            TextView tb = ModernUI.makeButton(
                ctx, names[i],
                sel ? 0xFF24355E : ModernUI.COL_CARD_SUB,
                sel ? ModernUI.COL_GOLD : ModernUI.COL_MUTED,
                sel ? ModernUI.COL_GOLD : 0x3363D2FF,
                v -> { activeTab = idx; rebuildUI(); }
            );
            tb.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
            if (i > 0) lp.leftMargin = ModernUI.dp(ctx, 5);
            tabBar.addView(tb, lp);
        }

        switch (activeTab) {
            case 0: buildMapTab(ctx); break;
            case 1: buildSleightsTab(ctx); break;
            case 2: buildSettingsTab(ctx); break;
            default: buildCheatsTab(ctx); break;
        }
    }

    private void buildMapTab(Context ctx) {
        // Floor selector row
        contentArea.addView(ModernUI.makeSettingRow(ctx, "Piso actual", FLOORS[selectedFloor], v -> {
            selectedFloor = (selectedFloor + 1) % FLOORS.length;
            rebuildUI();
        }));

        TextView legend = new TextView(ctx);
        legend.setText("Toca una sala para marcar: Vacía → Visitada → Guardado (S) → Moogle (M) → Jefe (★)");
        legend.setTextColor(ModernUI.COL_MUTED);
        legend.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10);
        legend.setPadding(0, 0, 0, ModernUI.dp(ctx, 6));
        contentArea.addView(legend);

        // 5x5 interactive room grid
        GridLayout grid = new GridLayout(ctx);
        grid.setColumnCount(5);
        grid.setRowCount(5);
        int cellSize = ModernUI.dp(ctx, 42);
        int margin = ModernUI.dp(ctx, 3);

        for (int i = 0; i < 25; i++) {
            final int idx = i;
            int st = roomGrid[i];
            String lbl = st == 0 ? "·" : (st == 1 ? "✓" : (st == 2 ? "S" : (st == 3 ? "M" : "★")));
            int bg = st == 0 ? 0xAA121B33 : (st == 1 ? 0xCC1E3D59 : (st == 2 ? 0xCC1F5C43 : (st == 3 ? 0xCC5C4B1F : 0xCC6B1F2E)));
            int fg = st == 0 ? 0xFF556588 : (st == 3 || st == 4 ? ModernUI.COL_GOLD : ModernUI.COL_TEXT);
            int stroke = st == 0 ? 0x3363D2FF : ModernUI.COL_GOLD;

            TextView cell = ModernUI.makeButton(ctx, lbl, bg, fg, stroke, v -> {
                roomGrid[idx] = (roomGrid[idx] + 1) % 5;
                rebuildUI();
            });
            cell.setPadding(0, 0, 0, 0);
            GridLayout.LayoutParams glp = new GridLayout.LayoutParams();
            glp.width = cellSize;
            glp.height = cellSize;
            glp.setMargins(margin, margin, margin, margin);
            grid.addView(cell, glp);
        }

        LinearLayout gridWrap = new LinearLayout(ctx);
        gridWrap.setGravity(Gravity.CENTER);
        gridWrap.addView(grid);
        contentArea.addView(gridWrap);

        // Reset Grid + Map Card Guide
        TextView clearBtn = ModernUI.makeButton(ctx, "Limpiar Mapa del Piso", ModernUI.COL_CARD_SUB, ModernUI.COL_MUTED, 0x339EB0D6, v -> {
            for (int i = 0; i < 25; i++) roomGrid[i] = 0;
            roomGrid[12] = 2;
            rebuildUI();
        });
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.topMargin = ModernUI.dp(ctx, 6);
        clp.bottomMargin = ModernUI.dp(ctx, 8);
        contentArea.addView(clearBtn, clp);

        TextView cardGuide = new TextView(ctx);
        cardGuide.setText(
            "NAIPES DE MAPA:\n" +
            "• Rojos: Enemigos / Combate (Oscuridad, Sincorazón)\n" +
            "• Azules: Apoyo (Reposo = Guardar, Tesoro = Cofre, Moogle = Tienda)\n" +
            "• Verdes: Ventaja en batalla (Fuego+, Hielo+, Ataque+)\n" +
            "• Dorados: Salas de Historia y Llave de Recompensas"
        );
        cardGuide.setTextColor(ModernUI.COL_MUTED);
        cardGuide.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10);
        cardGuide.setBackground(ModernUI.cardBg(ctx, ModernUI.COL_CARD_SUB, 0x33F2C96B, 10));
        cardGuide.setPadding(ModernUI.dp(ctx, 10), ModernUI.dp(ctx, 8), ModernUI.dp(ctx, 10), ModernUI.dp(ctx, 8));
        contentArea.addView(cardGuide);
    }

    private void buildSleightsTab(Context ctx) {
        for (String[] s : SLEIGHTS) {
            LinearLayout card = new LinearLayout(ctx);
            card.setOrientation(LinearLayout.VERTICAL);
            card.setBackground(ModernUI.cardBg(ctx, ModernUI.COL_CARD_SUB, 0x44F2C96B, 10));
            card.setPadding(ModernUI.dp(ctx, 10), ModernUI.dp(ctx, 7), ModernUI.dp(ctx, 10), ModernUI.dp(ctx, 7));

            TextView t = new TextView(ctx);
            t.setText(s[0]);
            t.setTextColor(ModernUI.COL_GOLD);
            t.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
            t.setTypeface(Typeface.DEFAULT_BOLD);
            card.addView(t);

            TextView combo = new TextView(ctx);
            combo.setText(s[1]);
            combo.setTextColor(ModernUI.COL_CYAN);
            combo.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
            combo.setTypeface(Typeface.DEFAULT_BOLD);
            card.addView(combo);

            TextView desc = new TextView(ctx);
            desc.setText(s[2]);
            desc.setTextColor(ModernUI.COL_MUTED);
            desc.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10);
            card.addView(desc);

            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            lp.bottomMargin = ModernUI.dp(ctx, 6);
            contentArea.addView(card, lp);
        }
    }

    private void buildSettingsTab(Context ctx) {
        // Quick Save/Load Row
        for (int slot = 1; slot <= 3; slot++) {
            final int s = slot;
            LinearLayout row = new LinearLayout(ctx);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setBackground(ModernUI.cardBg(ctx, ModernUI.COL_CARD_SUB, 0x3363D2FF, 10));
            row.setPadding(ModernUI.dp(ctx, 10), ModernUI.dp(ctx, 6), ModernUI.dp(ctx, 10), ModernUI.dp(ctx, 6));

            TextView lbl = new TextView(ctx);
            lbl.setText("Estado Slot " + s);
            lbl.setTextColor(ModernUI.COL_TEXT);
            lbl.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
            lbl.setTypeface(Typeface.DEFAULT_BOLD);
            row.addView(lbl, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

            row.addView(ModernUI.makeButton(ctx, "Guardar", 0xFF233864, ModernUI.COL_GOLD, 0x66F2C96B, v -> cb.onDualSaveState(s)));
            TextView loadBtn = ModernUI.makeButton(ctx, "Cargar", 0xFF1D3B4F, ModernUI.COL_CYAN, 0x6663D2FF, v -> cb.onDualLoadState(s));
            LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            llp.leftMargin = ModernUI.dp(ctx, 6);
            row.addView(loadBtn, llp);

            LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            rlp.bottomMargin = ModernUI.dp(ctx, 6);
            contentArea.addView(row, rlp);
        }

        contentArea.addView(ModernUI.makeSettingRow(ctx, "Velocidad (Fast-Forward)", cb.getDualFF() + "x", v -> {
            cb.onDualCycleFF();
            rebuildUI();
        }));
        contentArea.addView(ModernUI.makeSettingRow(ctx, "Shader HD", cb.getDualShaderName(), v -> {
            cb.onDualCycleShader();
            rebuildUI();
        }));
        contentArea.addView(ModernUI.makeSettingRow(ctx, "Color Remaster", cb.getDualColorName(), v -> {
            cb.onDualCycleColor();
            rebuildUI();
        }));
        contentArea.addView(ModernUI.makeSettingRow(ctx, "Pantalla Superior", cb.getDualAspectName(), v -> {
            cb.onDualCycleAspect();
            rebuildUI();
        }));
        contentArea.addView(ModernUI.makeSettingRow(ctx, "Melodías", cb.getDualAudioName(), v -> {
            cb.onDualCycleAudio();
            rebuildUI();
        }));
        contentArea.addView(ModernUI.makeCheatToggleRow(ctx, "Doblaje Español (es-ES)",
            cb.isDualNeuralTtsReady()
                ? "100% Diálogos (TTS Neuronal) + Combate ACTIVO"
                : "Combate offline ACTIVO (instala Google TTS para 100% diálogos)",
            cb.isDualVoiceDubEnabled(), v -> {
                cb.onDualToggleVoiceDub();
                rebuildUI();
            }));

        if (!cb.isDualNeuralTtsReady()) {
            TextView ttsBtn = ModernUI.makeButton(ctx, "INSTALAR VOCES NEURONALES es-ES (GRATIS EN PLAY)", 0xFF1E3A5F, ModernUI.COL_GOLD, ModernUI.COL_GOLD, v -> cb.onDualInstallTts());
            ttsBtn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10);
            LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            tlp.bottomMargin = ModernUI.dp(ctx, 6);
            contentArea.addView(ttsBtn, tlp);
        }

        // Character Voice Preview Bar (Sora, Donald, Goofy, Axel, Naminé, Riku, Marluxia)
        TextView vHdr = new TextView(ctx);
        vHdr.setText("PROBAR VOCES EN ESPAÑOL (es-ES):");
        vHdr.setTextColor(ModernUI.COL_GOLD);
        vHdr.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10);
        vHdr.setTypeface(Typeface.DEFAULT_BOLD);
        vHdr.setPadding(0, ModernUI.dp(ctx, 2), 0, ModernUI.dp(ctx, 4));
        contentArea.addView(vHdr);

        LinearLayout vRow1 = new LinearLayout(ctx);
        vRow1.setOrientation(LinearLayout.HORIZONTAL);
        addVoicePill(ctx, vRow1, "Sora", SpanishVoiceEngine.VOICE_SORA_FRIENDS);
        addVoicePill(ctx, vRow1, "Donald", SpanishVoiceEngine.VOICE_DONALD_MAGIC);
        addVoicePill(ctx, vRow1, "Goofy", SpanishVoiceEngine.VOICE_GOOFY_CHARGE);
        addVoicePill(ctx, vRow1, "Riku", SpanishVoiceEngine.VOICE_RIKU_QUOTE);
        LinearLayout.LayoutParams vlp1 = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        vlp1.bottomMargin = ModernUI.dp(ctx, 5);
        contentArea.addView(vRow1, vlp1);

        LinearLayout vRow2 = new LinearLayout(ctx);
        vRow2.setOrientation(LinearLayout.HORIZONTAL);
        addVoicePill(ctx, vRow2, "Axel", SpanishVoiceEngine.VOICE_AXEL_QUOTE);
        addVoicePill(ctx, vRow2, "Naminé", SpanishVoiceEngine.VOICE_NAMINE_QUOTE);
        addVoicePill(ctx, vRow2, "Marluxia", SpanishVoiceEngine.VOICE_MARLUXIA_QUOTE);
        addVoicePill(ctx, vRow2, "¡Piro!", SpanishVoiceEngine.VOICE_SORA_FIRE);
        LinearLayout.LayoutParams vlp2 = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        vlp2.bottomMargin = ModernUI.dp(ctx, 8);
        contentArea.addView(vRow2, vlp2);
        contentArea.addView(ModernUI.makeSettingRow(ctx, "Fluidez Ultra (60Hz Lock)", cb.isDualSmoothMotionEnabled() ? "ON (Suavizado)" : "OFF (Nativa)", v -> {
            cb.onDualToggleSmoothMotion();
            rebuildUI();
        }));
        contentArea.addView(ModernUI.makeSettingRow(ctx, "Botones táctiles arriba", cb.isTopControlsVisible() ? "VISIBLES" : "OCULTOS (LIMPIO)", v -> {
            cb.onDualToggleTopControls();
            rebuildUI();
        }));

        TextView byorBtn = ModernUI.makeButton(ctx, "CAMBIAR ROM / INICIO (BYOR)", 0xFF3A1F2E, 0xFFFF9DB5, 0x66FF9DB5, v -> cb.onDualOpenLauncher());
        contentArea.addView(byorBtn);
    }

    private void addVoicePill(Context ctx, LinearLayout row, String label, int eventId) {
        TextView btn = ModernUI.makeButton(ctx, label, 0xFF1F2F55, ModernUI.COL_CYAN, 0x5563D2FF, v -> cb.onDualPreviewVoice(eventId));
        btn.setTextSize(TypedValue.COMPLEX_UNIT_SP, 10);
        btn.setPadding(ModernUI.dp(ctx, 4), ModernUI.dp(ctx, 7), ModernUI.dp(ctx, 4), ModernUI.dp(ctx, 7));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        if (row.getChildCount() > 0) lp.leftMargin = ModernUI.dp(ctx, 4);
        row.addView(btn, lp);
    }

    private void buildCheatsTab(Context ctx) {
        int flags = cb.getDualCheatFlags();
        contentArea.addView(ModernUI.makeCheatToggleRow(ctx, "HP Infinito (Smart Guard)", "Vida de Sora congelada al máximo",
            (flags & NativeCore.CHEAT_INF_HP) != 0, v -> { cb.onDualToggleCheat(NativeCore.CHEAT_INF_HP); rebuildUI(); }));
        contentArea.addView(ModernUI.makeCheatToggleRow(ctx, "Puntos Moogle 99,999", "Sobres ilimitados en salas Moogle",
            (flags & NativeCore.CHEAT_MAX_MOOGLE) != 0, v -> { cb.onDualToggleCheat(NativeCore.CHEAT_MAX_MOOGLE); rebuildUI(); }));
        contentArea.addView(ModernUI.makeCheatToggleRow(ctx, "CP de Baraja 1,625", "Baraja sin límite de CP",
            (flags & NativeCore.CHEAT_MAX_CP) != 0, v -> { cb.onDualToggleCheat(NativeCore.CHEAT_MAX_CP); rebuildUI(); }));
        contentArea.addView(ModernUI.makeCheatToggleRow(ctx, "EXP Boost Rápido", "Sube de nivel rápidamente",
            (flags & NativeCore.CHEAT_FAST_EXP) != 0, v -> { cb.onDualToggleCheat(NativeCore.CHEAT_FAST_EXP); rebuildUI(); }));

        LinearLayout rawBox = new LinearLayout(ctx);
        rawBox.setOrientation(LinearLayout.HORIZONTAL);
        rawBox.setGravity(Gravity.CENTER_VERTICAL);
        rawBox.setBackground(ModernUI.cardBg(ctx, ModernUI.COL_CARD_SUB, 0x44F2C96B, 10));
        rawBox.setPadding(ModernUI.dp(ctx, 8), ModernUI.dp(ctx, 4), ModernUI.dp(ctx, 8), ModernUI.dp(ctx, 4));

        EditText input = new EditText(ctx);
        input.setHint("Código Raw/CB (82039C20 03E7)");
        input.setHintTextColor(ModernUI.COL_MUTED);
        input.setTextColor(ModernUI.COL_TEXT);
        input.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        input.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS);
        input.setBackground(null);
        rawBox.addView(input, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        rawBox.addView(ModernUI.makeButton(ctx, "OK", ModernUI.COL_GOLD, 0xFF080D1B, 0, v -> {
            boolean ok = cb.onDualAddRawCheat(input.getText().toString().trim());
            Toast.makeText(ctx, ok ? "Código activado" : "Formato inválido", Toast.LENGTH_SHORT).show();
            if (ok) rebuildUI();
        }));

        int rawCount = cb.getDualRawCheatCount();
        if (rawCount > 0) {
            TextView clr = ModernUI.makeButton(ctx, "X(" + rawCount + ")", 0xFF3A1F2E, 0xFFFF9DB5, 0, v -> {
                cb.onDualClearRawCheats();
                rebuildUI();
            });
            LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            clp.leftMargin = ModernUI.dp(ctx, 5);
            rawBox.addView(clr, clp);
        }
        contentArea.addView(rawBox);
    }
}
