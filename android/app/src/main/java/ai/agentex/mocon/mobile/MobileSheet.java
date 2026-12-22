package ai.agentex.mocon.mobile;

import android.app.Activity;
import android.app.Dialog;
import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageButton;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.Locale;
import java.util.function.Consumer;

/**
 * Unified rounded bottom sheet & bilingual (system-locale) copy helpers for Mocon Mobile 3.0.
 * Replaces jarring native AlertDialogs so secondary interactions stay inside the current context.
 */
final class MobileSheet {
    private MobileSheet() { }

    static boolean isZh() {
        return "zh".equalsIgnoreCase(Locale.getDefault().getLanguage());
    }

    static String t(String zh, String en) {
        return isZh() ? zh : en;
    }

    static Dialog show(Activity activity, MobileTheme theme, String title, String subtitle,
                       boolean tall, Consumer<LinearLayout> bodyBuilder) {
        Dialog dialog = new Dialog(activity);
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
        dialog.setCanceledOnTouchOutside(true);

        FrameLayout backdrop = new FrameLayout(activity);
        backdrop.setOnClickListener(v -> dialog.dismiss());

        LinearLayout sheet = new LinearLayout(activity);
        sheet.setOrientation(LinearLayout.VERTICAL);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(theme.surface);
        float r = MobileTheme.dp(activity, 24);
        bg.setCornerRadii(new float[]{r, r, r, r, 0, 0, 0, 0});
        bg.setStroke(Math.max(1, MobileTheme.dp(activity, 1)), theme.border);
        sheet.setBackground(bg);
        sheet.setClickable(true);
        sheet.setElevation(MobileTheme.dp(activity, 16));

        int padH = MobileTheme.dp(activity, 20);
        sheet.setPadding(padH, MobileTheme.dp(activity, 10), padH, MobileTheme.dp(activity, 20));

        // Top drag handle
        View handle = new View(activity);
        GradientDrawable handleBg = new GradientDrawable();
        handleBg.setColor(theme.border);
        handleBg.setCornerRadius(MobileTheme.dp(activity, 3));
        handle.setBackground(handleBg);
        LinearLayout.LayoutParams handleLp = new LinearLayout.LayoutParams(
            MobileTheme.dp(activity, 36), MobileTheme.dp(activity, 4));
        handleLp.gravity = Gravity.CENTER_HORIZONTAL;
        handleLp.bottomMargin = MobileTheme.dp(activity, 14);
        sheet.addView(handle, handleLp);

        // Header row
        LinearLayout header = new LinearLayout(activity);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout titleCol = new LinearLayout(activity);
        titleCol.setOrientation(LinearLayout.VERTICAL);
        if (title != null && !title.isEmpty()) {
            TextView tv = new TextView(activity);
            tv.setText(title);
            tv.setTextSize(18);
            tv.setTextColor(theme.ink);
            tv.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
            titleCol.addView(tv);
        }
        if (subtitle != null && !subtitle.isEmpty()) {
            TextView sub = new TextView(activity);
            sub.setText(subtitle);
            sub.setTextSize(13);
            sub.setTextColor(theme.note);
            sub.setPadding(0, MobileTheme.dp(activity, 3), 0, 0);
            titleCol.addView(sub);
        }
        header.addView(titleCol, new LinearLayout.LayoutParams(0, -2, 1));

        ImageButton close = new ImageButton(activity);
        close.setContentDescription(t("关闭", "Close"));
        close.setImageResource(R.drawable.ic_close);
        close.setImageTintList(android.content.res.ColorStateList.valueOf(theme.note));
        close.setBackground(theme.rounded(activity, theme.surfaceAlt, 18, 0));
        close.setPadding(MobileTheme.dp(activity, 8), MobileTheme.dp(activity, 8),
            MobileTheme.dp(activity, 8), MobileTheme.dp(activity, 8));
        close.setOnClickListener(v -> dialog.dismiss());
        header.addView(close, new LinearLayout.LayoutParams(
            MobileTheme.dp(activity, 34), MobileTheme.dp(activity, 34)));
        sheet.addView(header, new LinearLayout.LayoutParams(-1, -2));

        ScrollView scroll = new ScrollView(activity);
        scroll.setVerticalScrollBarEnabled(false);
        LinearLayout body = new LinearLayout(activity);
        body.setOrientation(LinearLayout.VERTICAL);
        body.setPadding(0, MobileTheme.dp(activity, 14), 0, MobileTheme.dp(activity, 4));
        scroll.addView(body);

        int screenH = activity.getResources().getDisplayMetrics().heightPixels;
        int maxBodyH = Math.round(screenH * (tall ? 0.78f : 0.62f));
        LinearLayout.LayoutParams scrollLp = new LinearLayout.LayoutParams(-1, -2);
        sheet.addView(scroll, scrollLp);
        scroll.addOnLayoutChangeListener((v, l, t0, r0, b, ol, ot, or0, ob) -> {
            if (v.getHeight() > maxBodyH) {
                ViewGroup.LayoutParams lp = v.getLayoutParams();
                lp.height = maxBodyH;
                v.setLayoutParams(lp);
            }
        });

        bodyBuilder.accept(body);

        FrameLayout.LayoutParams sheetLp = new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM);
        backdrop.addView(sheet, sheetLp);

        if (Build.VERSION.SDK_INT >= 30) {
            backdrop.setOnApplyWindowInsetsListener((v, insets) -> {
                int nav = insets.getInsets(WindowInsets.Type.systemBars()).bottom;
                int ime = insets.getInsets(WindowInsets.Type.ime()).bottom;
                sheet.setPadding(padH, MobileTheme.dp(activity, 10), padH,
                    Math.max(nav, ime) + MobileTheme.dp(activity, 18));
                return insets;
            });
        }

        dialog.setContentView(backdrop);
        Window w = dialog.getWindow();
        if (w != null) {
            w.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
            w.setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT);
            w.setDimAmount(0.45f);
            w.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE
                | WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE);
            if (Build.VERSION.SDK_INT >= 30) w.setDecorFitsSystemWindows(false);
        }

        // Smooth slide-up entrance
        sheet.setTranslationY(MobileTheme.dp(activity, 120));
        sheet.setAlpha(0.85f);
        dialog.show();
        sheet.animate().translationY(0f).alpha(1f).setDuration(190).start();
        return dialog;
    }

    static void showKeyboard(Context context, View target) {
        if (target == null) return;
        target.requestFocus();
        target.postDelayed(() -> {
            InputMethodManager imm = context.getSystemService(InputMethodManager.class);
            if (imm != null) imm.showSoftInput(target, InputMethodManager.SHOW_IMPLICIT);
        }, 60);
    }

    /**
     * 6-digit OTP-style segmented pairing code sheet with auto-opening numeric keyboard.
     */
    static void showSixDigitPairingSheet(Activity activity, MobileTheme theme, String initialHub,
                                         Consumer<String> onSubmitCode) {
        final Dialog[] ref = new Dialog[1];
        ref[0] = show(activity, theme,
            t("输入 6 位配对码", "Enter 6-digit pairing code"),
            t("打开电脑端 Mocon，查看显示的 6 位数字配对码", "Open Mocon on your computer to view the 6-digit code"),
            false, body -> {
                // Hidden-ish backing EditText + 6 visual digit boxes for rock-solid paste & backspace
                EditText hiddenInput = new EditText(activity);
                hiddenInput.setInputType(InputType.TYPE_CLASS_NUMBER);
                hiddenInput.setFilters(new InputFilter[]{new InputFilter.LengthFilter(6)});
                hiddenInput.setCursorVisible(false);
                hiddenInput.setTextColor(Color.TRANSPARENT);
                hiddenInput.setBackground(null);
                hiddenInput.setImeOptions(EditorInfo.IME_ACTION_DONE);

                FrameLayout boxWrap = new FrameLayout(activity);
                LinearLayout boxes = new LinearLayout(activity);
                boxes.setOrientation(LinearLayout.HORIZONTAL);
                boxes.setGravity(Gravity.CENTER);
                TextView[] cells = new TextView[6];
                for (int i = 0; i < 6; i++) {
                    TextView cell = new TextView(activity);
                    cell.setGravity(Gravity.CENTER);
                    cell.setTextSize(22);
                    cell.setTextColor(theme.ink);
                    cell.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
                    cell.setBackground(theme.rounded(activity, theme.surfaceAlt, 14, theme.border));
                    LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, MobileTheme.dp(activity, 54), 1);
                    if (i > 0) lp.setMarginStart(MobileTheme.dp(activity, 8));
                    boxes.addView(cell, lp);
                    cells[i] = cell;
                }
                boxWrap.addView(boxes, new FrameLayout.LayoutParams(-1, -2));
                boxWrap.addView(hiddenInput, new FrameLayout.LayoutParams(-1, MobileTheme.dp(activity, 54)));
                LinearLayout.LayoutParams wrapLp = new LinearLayout.LayoutParams(-1, -2);
                wrapLp.bottomMargin = MobileTheme.dp(activity, 12);
                body.addView(boxWrap, wrapLp);

                TextView hint = new TextView(activity);
                hint.setText(initialHub != null && !initialHub.isEmpty()
                    ? t("将通过局域网直连：", "Direct Wi-Fi node: ") + initialHub
                    : t("输满 6 位数字将自动开始连接", "Connects automatically once all 6 digits are entered"));
                hint.setTextSize(12.5f);
                hint.setTextColor(initialHub != null && !initialHub.isEmpty() ? theme.accent : theme.note);
                hint.setGravity(Gravity.CENTER);
                hint.setPadding(0, 0, 0, MobileTheme.dp(activity, 14));
                body.addView(hint);

                Button connectBtn = new Button(activity);
                connectBtn.setText(t("立即连接", "Connect"));
                connectBtn.setAllCaps(false);
                connectBtn.setTextSize(15);
                connectBtn.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
                connectBtn.setTextColor(theme.actionInk);
                connectBtn.setBackgroundTintList(null);
                connectBtn.setBackground(theme.rounded(activity, theme.actionBg, 24, 0));
                connectBtn.setMinimumHeight(MobileTheme.dp(activity, 48));
                connectBtn.setEnabled(false);
                connectBtn.setAlpha(0.5f);
                body.addView(connectBtn, new LinearLayout.LayoutParams(-1, -2));

                Runnable submit = () -> {
                    String digits = hiddenInput.getText().toString().replaceAll("[^0-9]", "");
                    if (digits.length() != 6) {
                        hint.setText(t("请输入完整的 6 位数字配对码", "Enter all 6 digits from your computer."));
                        hint.setTextColor(0xffef4444);
                        return;
                    }
                    if (ref[0] != null) ref[0].dismiss();
                    onSubmitCode.accept(digits);
                };
                connectBtn.setOnClickListener(v -> submit.run());
                boxWrap.setOnClickListener(v -> showKeyboard(activity, hiddenInput));

                hiddenInput.addTextChangedListener(new TextWatcher() {
                    @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) { }
                    @Override public void onTextChanged(CharSequence s, int start, int before, int count) { }
                    @Override public void afterTextChanged(Editable s) {
                        String digits = s.toString().replaceAll("[^0-9]", "");
                        for (int i = 0; i < 6; i++) {
                            boolean filled = i < digits.length();
                            boolean active = i == digits.length();
                            cells[i].setText(filled ? String.valueOf(digits.charAt(i)) : "");
                            cells[i].setBackground(theme.rounded(activity, theme.surfaceAlt, 14,
                                active || filled ? theme.accent : theme.border));
                        }
                        boolean ready = digits.length() == 6;
                        connectBtn.setEnabled(ready);
                        connectBtn.setAlpha(ready ? 1f : 0.5f);
                        if (ready) {
                            hiddenInput.postDelayed(submit, 90);
                        }
                    }
                });
                hiddenInput.setOnEditorActionListener((v, actionId, event) -> {
                    if (actionId == EditorInfo.IME_ACTION_DONE) {
                        submit.run();
                        return true;
                    }
                    return false;
                });

                showKeyboard(activity, hiddenInput);
            });
    }
}
