package com.khcom.recomp;

import android.content.Context;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

public final class ModernUI {
    public static final int COL_BG_TOP    = 0xFF070B17;
    public static final int COL_BG_BOT    = 0xFF121C36;
    public static final int COL_CARD      = 0xE6131D38;
    public static final int COL_CARD_SUB  = 0xCC1B284A;
    public static final int COL_GOLD      = 0xFFF2C96B;
    public static final int COL_CYAN      = 0xFF63D2FF;
    public static final int COL_TEXT      = 0xFFF3F6FF;
    public static final int COL_MUTED     = 0xFF9EB0D6;
    public static final int COL_STROKE    = 0x55F2C96B;

    public static int dp(Context ctx, int dp) {
        return Math.round(TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP, dp, ctx.getResources().getDisplayMetrics()));
    }

    public static GradientDrawable bgGradient() {
        GradientDrawable g = new GradientDrawable(
            GradientDrawable.Orientation.TL_BR,
            new int[] { COL_BG_TOP, COL_BG_BOT }
        );
        return g;
    }

    public static GradientDrawable cardBg(Context ctx, int fill, int stroke, int radiusDp) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(fill);
        g.setCornerRadius(dp(ctx, radiusDp));
        if (stroke != 0) {
            g.setStroke(dp(ctx, 1), stroke);
        }
        return g;
    }

    public static TextView makeButton(Context ctx, String text, int bg, int fg, int stroke, View.OnClickListener onClick) {
        TextView tv = new TextView(ctx);
        tv.setText(text);
        tv.setTextColor(fg);
        tv.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        tv.setTypeface(Typeface.DEFAULT_BOLD);
        tv.setGravity(Gravity.CENTER);
        tv.setBackground(cardBg(ctx, bg, stroke, 12));
        int px = dp(ctx, 14);
        int py = dp(ctx, 10);
        tv.setPadding(px, py, px, py);
        tv.setOnClickListener(onClick);
        return tv;
    }

    public static LinearLayout makeSettingRow(Context ctx, String title, String value, View.OnClickListener onClick) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setBackground(cardBg(ctx, COL_CARD_SUB, 0x3363D2FF, 12));
        int p = dp(ctx, 12);
        row.setPadding(p, dp(ctx, 10), p, dp(ctx, 10));

        TextView left = new TextView(ctx);
        left.setText(title);
        left.setTextColor(COL_TEXT);
        left.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        left.setTypeface(Typeface.DEFAULT_BOLD);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        row.addView(left, lp);

        TextView right = new TextView(ctx);
        right.setText(value);
        right.setTextColor(COL_GOLD);
        right.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        right.setTypeface(Typeface.DEFAULT_BOLD);
        row.addView(right);

        row.setOnClickListener(onClick);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.bottomMargin = dp(ctx, 8);
        row.setLayoutParams(rlp);
        return row;
    }

    public static LinearLayout makeCheatToggleRow(Context ctx, String title, String subtitle, boolean enabled, View.OnClickListener onClick) {
        LinearLayout row = new LinearLayout(ctx);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setBackground(cardBg(ctx, enabled ? 0xCC1E335A : COL_CARD_SUB, enabled ? COL_GOLD : 0x3363D2FF, 12));
        int p = dp(ctx, 12);
        row.setPadding(p, dp(ctx, 9), p, dp(ctx, 9));

        LinearLayout textCol = new LinearLayout(ctx);
        textCol.setOrientation(LinearLayout.VERTICAL);

        TextView t = new TextView(ctx);
        t.setText(title);
        t.setTextColor(COL_TEXT);
        t.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        t.setTypeface(Typeface.DEFAULT_BOLD);
        textCol.addView(t);

        TextView s = new TextView(ctx);
        s.setText(subtitle);
        s.setTextColor(COL_MUTED);
        s.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        textCol.addView(s);

        row.addView(textCol, new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        TextView badge = new TextView(ctx);
        badge.setText(enabled ? "ON" : "OFF");
        badge.setTextColor(enabled ? 0xFF080D1B : COL_MUTED);
        badge.setTextSize(TypedValue.COMPLEX_UNIT_SP, 11);
        badge.setTypeface(Typeface.DEFAULT_BOLD);
        badge.setBackground(cardBg(ctx, enabled ? COL_GOLD : 0x44334466, 0, 8));
        badge.setPadding(dp(ctx, 10), dp(ctx, 4), dp(ctx, 10), dp(ctx, 4));
        row.addView(badge);

        row.setOnClickListener(onClick);
        LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        rlp.bottomMargin = dp(ctx, 8);
        row.setLayoutParams(rlp);
        return row;
    }
}
