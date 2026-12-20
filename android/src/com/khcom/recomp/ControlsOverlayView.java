package com.khcom.recomp;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RectF;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;

public final class ControlsOverlayView extends View {
    public interface Listener {
        void onTouchKeysChanged(int mask);
        void onMenuRequested();
        void onFastForwardToggle();
    }

    private final Listener listener;
    private final Paint fillPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint activePaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint strokePaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint textPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint hudBgPaint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint hudTextPaint = new Paint(Paint.ANTI_ALIAS_FLAG);

    private int activeMask = 0;
    private boolean touchVisible = true;
    private boolean dualCleanMode = false;
    private int opacity = 150; // 0..255
    private boolean haptics = true;
    private int ffMultiplier = 1;
    private String telemetryText = "";
    private boolean showTelemetry = true;

    // Hitboxes recomputed on layout
    private float dpadCx, dpadCy, dpadR;
    private float btnACx, btnACy, btnR;
    private float btnBCx, btnBCy;
    private final RectF rectL = new RectF();
    private final RectF rectR = new RectF();
    private final RectF rectSelect = new RectF();
    private final RectF rectStart = new RectF();
    private final RectF rectMenu = new RectF();
    private final RectF rectFF = new RectF();

    public ControlsOverlayView(Context context, Listener listener) {
        super(context);
        this.listener = listener;
        setClickable(true);
        setFocusable(false);

        strokePaint.setStyle(Paint.Style.STROKE);
        strokePaint.setStrokeWidth(3f);

        textPaint.setTextAlign(Paint.Align.CENTER);
        textPaint.setFakeBoldText(true);

        hudBgPaint.setColor(0x990B1020);
        hudTextPaint.setColor(0xFFE6D59B);
        hudTextPaint.setTextSize(28f);
        hudTextPaint.setFakeBoldText(true);
    }

    public void setTouchVisible(boolean visible) {
        if (this.touchVisible != visible) {
            this.touchVisible = visible;
            invalidate();
        }
    }

    public boolean isTouchVisible() {
        return touchVisible && !dualCleanMode;
    }

    public void setDualScreenCleanMode(boolean clean) {
        if (this.dualCleanMode != clean) {
            this.dualCleanMode = clean;
            invalidate();
        }
    }

    public void setOpacity(int alpha) {
        this.opacity = Math.max(40, Math.min(230, alpha));
        invalidate();
    }

    public int getOpacity() {
        return opacity;
    }

    public void setFastForwardMultiplier(int mult) {
        this.ffMultiplier = mult;
        invalidate();
    }

    public void setTelemetry(String text, boolean show) {
        this.telemetryText = text;
        this.showTelemetry = show;
        postInvalidate();
    }

    @Override
    protected void onSizeChanged(int w, int h, int oldw, int oldh) {
        super.onSizeChanged(w, h, oldw, oldh);
        float minDim = Math.min(w, h);
        float pad = minDim * 0.045f;

        dpadR = minDim * 0.21f;
        dpadCx = pad + dpadR * 1.05f;
        dpadCy = h - pad - dpadR * 1.05f;

        btnR = minDim * 0.095f;
        btnACx = w - pad - btnR * 1.0f;
        btnACy = h - pad - btnR * 2.15f;
        btnBCx = w - pad - btnR * 2.55f;
        btnBCy = h - pad - btnR * 1.15f;

        float trigW = minDim * 0.24f;
        float trigH = minDim * 0.105f;
        rectL.set(pad, pad, pad + trigW, pad + trigH);
        rectR.set(w - pad - trigW, pad, w - pad, pad + trigH);

        float pillW = minDim * 0.18f;
        float pillH = minDim * 0.075f;
        float midX = w * 0.5f;
        rectSelect.set(midX - pillW - pad * 0.6f, h - pad - pillH, midX - pad * 0.6f, h - pad);
        rectStart.set(midX + pad * 0.6f, h - pad - pillH, midX + pillW + pad * 0.6f, h - pad);

        float topPillW = minDim * 0.16f;
        float topPillH = minDim * 0.075f;
        rectMenu.set(midX - topPillW - pad * 0.4f, pad, midX - pad * 0.4f, pad + topPillH);
        rectFF.set(midX + pad * 0.4f, pad, midX + topPillW + pad * 0.4f, pad + topPillH);

        textPaint.setTextSize(minDim * 0.048f);
        hudTextPaint.setTextSize(minDim * 0.028f);
    }

    @Override
    protected void onDraw(Canvas c) {
        super.onDraw(c);
        if (dualCleanMode) return;

        // Top QoL pills (always visible lightly even with gamepad)
        int topAlpha = touchVisible ? opacity : Math.min(opacity, 95);
        drawPill(c, rectMenu, "MENU", false, topAlpha, 0xFF1A2542, 0xFFD9B65E);
        String ffLabel = ffMultiplier > 1 ? ("FF " + ffMultiplier + "x") : "FF 1x";
        drawPill(c, rectFF, ffLabel, ffMultiplier > 1, topAlpha, 0xFF1A2542, 0xFF63D2FF);

        // Optional Recomp Telemetry pill
        if (showTelemetry && telemetryText != null && !telemetryText.isEmpty()) {
            float tw = hudTextPaint.measureText(telemetryText);
            float tx = getWidth() * 0.5f - tw * 0.5f;
            float ty = rectMenu.bottom + hudTextPaint.getTextSize() * 1.45f;
            c.drawRoundRect(tx - 14f, ty - hudTextPaint.getTextSize(), tx + tw + 14f, ty + 10f, 12f, 12f, hudBgPaint);
            c.drawText(telemetryText, tx, ty, hudTextPaint);
        }

        if (!touchVisible) return;

        // L / R triggers
        drawPill(c, rectL, "L", (activeMask & NativeCore.KEY_L) != 0, opacity, 0xFF162038, 0xFFB8C7E8);
        drawPill(c, rectR, "R", (activeMask & NativeCore.KEY_R) != 0, opacity, 0xFF162038, 0xFFB8C7E8);

        // SELECT / START
        drawPill(c, rectSelect, "SELECT", (activeMask & NativeCore.KEY_SELECT) != 0, opacity, 0xFF162038, 0xFFB8C7E8);
        drawPill(c, rectStart, "START", (activeMask & NativeCore.KEY_START) != 0, opacity, 0xFF162038, 0xFFD9B65E);

        // D-Pad (KH dark navy + gold trim)
        drawDpad(c);

        // A / B buttons (Kingdom Hearts Gold & Royal Blue accents)
        drawCircleButton(c, btnACx, btnACy, btnR, "A", (activeMask & NativeCore.KEY_A) != 0, 0xFF283A6B, 0xFFF2C96B);
        drawCircleButton(c, btnBCx, btnBCy, btnR, "B", (activeMask & NativeCore.KEY_B) != 0, 0xFF283A6B, 0xFF70C8FF);
    }

    private void drawDpad(Canvas c) {
        fillPaint.setColor(0xFF141D33);
        fillPaint.setAlpha(opacity);
        strokePaint.setColor(0xFFD9B65E);
        strokePaint.setAlpha(Math.min(255, opacity + 40));

        // Base ring
        c.drawCircle(dpadCx, dpadCy, dpadR, fillPaint);
        c.drawCircle(dpadCx, dpadCy, dpadR, strokePaint);

        float armW = dpadR * 0.36f;
        float armL = dpadR * 0.86f;
        // Cross arms
        drawArm(c, dpadCx - armW, dpadCy - armL, dpadCx + armW, dpadCy - armW * 0.3f, (activeMask & NativeCore.KEY_UP) != 0);
        drawArm(c, dpadCx - armW, dpadCy + armW * 0.3f, dpadCx + armW, dpadCy + armL, (activeMask & NativeCore.KEY_DOWN) != 0);
        drawArm(c, dpadCx - armL, dpadCy - armW, dpadCx - armW * 0.3f, dpadCy + armW, (activeMask & NativeCore.KEY_LEFT) != 0);
        drawArm(c, dpadCx + armW * 0.3f, dpadCy - armW, dpadCx + armL, dpadCy + armW, (activeMask & NativeCore.KEY_RIGHT) != 0);
    }

    private void drawArm(Canvas c, float l, float t, float r, float b, boolean pressed) {
        Paint p = pressed ? activePaint : fillPaint;
        p.setColor(pressed ? 0xFFF2C96B : 0xFF25355C);
        p.setAlpha(pressed ? Math.min(255, opacity + 65) : Math.min(255, opacity + 25));
        c.drawRoundRect(l, t, r, b, 14f, 14f, p);
    }

    private void drawCircleButton(Canvas c, float cx, float cy, float r, String label, boolean pressed, int baseColor, int accent) {
        fillPaint.setColor(pressed ? accent : baseColor);
        fillPaint.setAlpha(pressed ? Math.min(255, opacity + 75) : opacity);
        strokePaint.setColor(accent);
        strokePaint.setAlpha(Math.min(255, opacity + 55));

        c.drawCircle(cx, cy, r, fillPaint);
        c.drawCircle(cx, cy, r, strokePaint);

        textPaint.setColor(pressed ? 0xFF0B1020 : accent);
        textPaint.setAlpha(Math.min(255, opacity + 80));
        c.drawText(label, cx, cy + textPaint.getTextSize() * 0.35f, textPaint);
    }

    private void drawPill(Canvas c, RectF rect, String label, boolean pressed, int alpha, int baseColor, int accent) {
        fillPaint.setColor(pressed ? accent : baseColor);
        fillPaint.setAlpha(pressed ? Math.min(255, alpha + 70) : alpha);
        strokePaint.setColor(accent);
        strokePaint.setAlpha(Math.min(255, alpha + 50));

        float radius = rect.height() * 0.45f;
        c.drawRoundRect(rect, radius, radius, fillPaint);
        c.drawRoundRect(rect, radius, radius, strokePaint);

        textPaint.setColor(pressed ? 0xFF0B1020 : accent);
        textPaint.setAlpha(Math.min(255, alpha + 80));
        float savedSize = textPaint.getTextSize();
        textPaint.setTextSize(rect.height() * 0.44f);
        c.drawText(label, rect.centerX(), rect.centerY() + textPaint.getTextSize() * 0.35f, textPaint);
        textPaint.setTextSize(savedSize);
    }

    @Override
    public boolean onTouchEvent(MotionEvent ev) {
        int action = ev.getActionMasked();
        int actionIdx = ev.getActionIndex();

        // Check Menu & FF tap on ACTION_DOWN / ACTION_POINTER_DOWN
        if (action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_POINTER_DOWN) {
            float x = ev.getX(actionIdx);
            float y = ev.getY(actionIdx);
            if (rectMenu.contains(x, y)) {
                if (haptics) performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                listener.onMenuRequested();
                return true;
            }
            if (rectFF.contains(x, y)) {
                if (haptics) performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
                listener.onFastForwardToggle();
                return true;
            }
            if (!touchVisible) {
                touchVisible = true;
                invalidate();
            }
        }

        int newMask = 0;
        int count = ev.getPointerCount();
        for (int i = 0; i < count; i++) {
            if ((action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_POINTER_UP || action == MotionEvent.ACTION_CANCEL)
                && i == actionIdx) {
                continue;
            }
            float x = ev.getX(i);
            float y = ev.getY(i);

            // D-Pad (8-way with deadzone)
            float dx = x - dpadCx;
            float dy = y - dpadCy;
            float dist = (float) Math.hypot(dx, dy);
            if (dist <= dpadR * 1.45f && dist >= dpadR * 0.18f) {
                double angle = Math.toDegrees(Math.atan2(dy, dx)); // -180..180
                if (angle > -67.5 && angle < 67.5) newMask |= NativeCore.KEY_RIGHT;
                if (angle > 112.5 || angle < -112.5) newMask |= NativeCore.KEY_LEFT;
                if (angle > 22.5 && angle < 157.5) newMask |= NativeCore.KEY_DOWN;
                if (angle < -22.5 && angle > -157.5) newMask |= NativeCore.KEY_UP;
            }

            if (Math.hypot(x - btnACx, y - btnACy) <= btnR * 1.35f) newMask |= NativeCore.KEY_A;
            if (Math.hypot(x - btnBCx, y - btnBCy) <= btnR * 1.35f) newMask |= NativeCore.KEY_B;
            if (hitExpand(rectL, x, y, 22f)) newMask |= NativeCore.KEY_L;
            if (hitExpand(rectR, x, y, 22f)) newMask |= NativeCore.KEY_R;
            if (hitExpand(rectSelect, x, y, 18f)) newMask |= NativeCore.KEY_SELECT;
            if (hitExpand(rectStart, x, y, 18f)) newMask |= NativeCore.KEY_START;
        }

        if (newMask != activeMask) {
            if (haptics && (newMask & ~activeMask) != 0) {
                performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP);
            }
            activeMask = newMask;
            listener.onTouchKeysChanged(activeMask);
            invalidate();
        }
        return true;
    }

    private static boolean hitExpand(RectF r, float x, float y, float pad) {
        return x >= r.left - pad && x <= r.right + pad && y >= r.top - pad && y <= r.bottom + pad;
    }
}
