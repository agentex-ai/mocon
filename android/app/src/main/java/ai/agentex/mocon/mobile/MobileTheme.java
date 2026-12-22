package ai.agentex.mocon.mobile;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.text.SpannableStringBuilder;
import android.text.TextUtils;
import android.text.method.ArrowKeyMovementMethod;
import android.text.method.LinkMovementMethod;
import android.text.style.BackgroundColorSpan;
import android.text.style.ClickableSpan;
import android.text.style.ForegroundColorSpan;
import android.text.style.RelativeSizeSpan;
import android.text.style.StyleSpan;
import android.text.style.TypefaceSpan;
import android.view.Gravity;
import android.view.View;
import android.view.Window;
import android.view.WindowInsetsController;
import android.widget.HorizontalScrollView;
import android.widget.ImageButton;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Dual Light/Dark design tokens and rich-content components for Mocon Mobile 2.0.
 * Light mode follows WorkBuddy's airy minimalist white aesthetic; Dark mode follows
 * ChatGPT's matte charcoal floating-chrome aesthetic, accented with Mocon emerald.
 */
final class MobileTheme {
    static final String PREF_THEME_MODE = "theme_mode";
    static final String MODE_SYSTEM = "system";
    static final String MODE_LIGHT = "light";
    static final String MODE_DARK = "dark";

    final boolean dark;
    final int background;
    final int canvas;
    final int surface;
    final int surfaceAlt;
    final int pillBg;
    final int pillBorder;
    final int border;
    final int grid;
    final int ink;
    final int note;
    final int muted;
    final int accent;
    final int accentEnd;
    final int accentSoft;
    final int online;
    final int bubbleBg;
    final int bubbleInk;
    final int actionBg;
    final int actionInk;
    final int disabledBg;
    final int tableHead;
    final int navBg;
    final int codeBg;
    final int rippleLight;
    final int rippleAccent;

    private MobileTheme(boolean dark) {
        this.dark = dark;
        if (dark) {
            background = 0xff161817;
            canvas = 0xff161817;
            surface = 0xff212523;
            surfaceAlt = 0xff282d2b;
            pillBg = 0xe62a2e2c;
            pillBorder = 0x1fffffff;
            border = 0x1affffff;
            grid = 0x14ffffff;
            ink = 0xfff3f6f4;
            note = 0xffa0aca7;
            muted = 0xff6e7b76;
            accent = 0xff2ec896;
            accentEnd = 0xff1ea67a;
            accentSoft = 0x262ec896;
            online = 0xff22c55e;
            bubbleBg = 0xff272d2b;
            bubbleInk = 0xfff3f6f4;
            actionBg = 0xfff4f6f5;
            actionInk = 0xff141917;
            disabledBg = 0xff2c312f;
            tableHead = 0xff282d2b;
            navBg = 0xf5161817;
            codeBg = 0xff2c3330;
            rippleLight = 0x26000000;
            rippleAccent = 0x282ec896;
        } else {
            background = 0xffffffff;
            canvas = 0xfff7f8f7;
            surface = 0xffffffff;
            surfaceAlt = 0xfff2f5f3;
            pillBg = 0xf5ffffff;
            pillBorder = 0x1811241e;
            border = 0x1611241e;
            grid = 0x1211241e;
            ink = 0xff111a17;
            note = 0xff52625c;
            muted = 0xff83918c;
            accent = 0xff155844;
            accentEnd = 0xff226c53;
            accentSoft = 0x18155844;
            online = 0xff16a34a;
            bubbleBg = 0xffeef3f0;
            bubbleInk = 0xff111a17;
            actionBg = 0xff142d27;
            actionInk = 0xffffffff;
            disabledBg = 0xffe4eae7;
            tableHead = 0xfff5f7f6;
            navBg = 0xf7ffffff;
            codeBg = 0xffedf2ef;
            rippleLight = 0x33ffffff;
            rippleAccent = 0x1a155844;
        }
    }

    static MobileTheme resolve(Context context, String preference) {
        boolean isDark;
        if (MODE_DARK.equals(preference)) {
            isDark = true;
        } else if (MODE_LIGHT.equals(preference)) {
            isDark = false;
        } else {
            int night = context.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
            isDark = night == Configuration.UI_MODE_NIGHT_YES;
        }
        return new MobileTheme(isDark);
    }

    int[] topScrimColors() {
        int base = background & 0x00ffffff;
        return new int[]{0xf5000000 | base, 0xc8000000 | base, base};
    }

    int[] bottomScrimColors() {
        int base = background & 0x00ffffff;
        return new int[]{0xf8000000 | base, 0xd8000000 | base, base};
    }

    @SuppressWarnings("deprecation")
    void applySystemBars(Activity activity) {
        Window window = activity.getWindow();
        if (window == null) return;
        window.setStatusBarColor(0x00000000);
        window.setNavigationBarColor(0x00000000);
        View decor = window.getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController controller = window.getInsetsController();
            if (controller != null) {
                int mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                    | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                controller.setSystemBarsAppearance(dark ? 0 : mask, mask);
            }
        } else if (decor != null) {
            int flags = decor.getSystemUiVisibility();
            int lightFlags = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
            decor.setSystemUiVisibility(dark ? (flags & ~lightFlags) : (flags | lightFlags));
        }
    }

    GradientDrawable rounded(Context context, int fill, int radiusDp, int borderColor) {
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(fill);
        shape.setCornerRadius(dp(context, radiusDp));
        if (borderColor != 0) shape.setStroke(Math.max(1, dp(context, 1)), borderColor);
        return shape;
    }

    GradientDrawable dot(Context context, int color) {
        GradientDrawable shape = new GradientDrawable();
        shape.setShape(GradientDrawable.OVAL);
        shape.setColor(color);
        shape.setStroke(Math.max(1, dp(context, 1)), background);
        return shape;
    }

    static int dp(Context context, int value) {
        return Math.round(value * context.getResources().getDisplayMetrics().density);
    }

    // Lightweight Markdown renderer preserving existing spans (such as Mocon citation links).
    private static final Pattern BOLD = Pattern.compile("\\*\\*([^\\*\\r\\n]+?)\\*\\*");
    private static final Pattern CODE = Pattern.compile("`([^`\\r\\n]+?)`");

    static SpannableStringBuilder formatInlineMarkdown(SpannableStringBuilder source, MobileTheme theme) {
        SpannableStringBuilder out = new SpannableStringBuilder();
        String full = source.toString();
        String[] lines = full.split("\n", -1);
        int cursor = 0;
        for (int idx = 0; idx < lines.length; idx++) {
            String raw = lines[idx];
            int lineStart = cursor;
            cursor += raw.length() + 1;
            int headingLevel = 0;
            int contentOffset = 0;
            if (raw.startsWith("### ")) {
                headingLevel = 3;
                contentOffset = 4;
            } else if (raw.startsWith("## ")) {
                headingLevel = 2;
                contentOffset = 3;
            } else if (raw.startsWith("# ")) {
                headingLevel = 1;
                contentOffset = 2;
            } else if (raw.startsWith("- ") || raw.startsWith("* ")) {
                out.append("•  ");
                contentOffset = 2;
            }
            int outLineStart = out.length();
            if (contentOffset < raw.length()) {
                out.append(source, lineStart + contentOffset, lineStart + raw.length());
            }
            if (headingLevel > 0 && out.length() > outLineStart) {
                float scale = headingLevel == 1 ? 1.18f : headingLevel == 2 ? 1.10f : 1.04f;
                out.setSpan(new StyleSpan(Typeface.BOLD), outLineStart, out.length(),
                    SpannableStringBuilder.SPAN_EXCLUSIVE_EXCLUSIVE);
                out.setSpan(new RelativeSizeSpan(scale), outLineStart, out.length(),
                    SpannableStringBuilder.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
            if (idx < lines.length - 1) out.append('\n');
        }

        // Bold **...**
        stripAndSpan(out, BOLD, (builder, start, end) ->
            builder.setSpan(new StyleSpan(Typeface.BOLD), start, end,
                SpannableStringBuilder.SPAN_EXCLUSIVE_EXCLUSIVE));
        // Inline `code`
        stripAndSpan(out, CODE, (builder, start, end) -> {
            builder.setSpan(new TypefaceSpan("monospace"), start, end,
                SpannableStringBuilder.SPAN_EXCLUSIVE_EXCLUSIVE);
            builder.setSpan(new BackgroundColorSpan(theme.codeBg), start, end,
                SpannableStringBuilder.SPAN_EXCLUSIVE_EXCLUSIVE);
            builder.setSpan(new ForegroundColorSpan(theme.ink), start, end,
                SpannableStringBuilder.SPAN_EXCLUSIVE_EXCLUSIVE);
        });
        return out;
    }

    private interface SpanApplier {
        void apply(SpannableStringBuilder builder, int start, int end);
    }

    private static void stripAndSpan(SpannableStringBuilder builder, Pattern pattern, SpanApplier applier) {
        List<int[]> ranges = new ArrayList<>();
        Matcher matcher = pattern.matcher(builder);
        while (matcher.find()) {
            ranges.add(new int[]{matcher.start(), matcher.end(), matcher.start(1), matcher.end(1)});
        }
        for (int i = ranges.size() - 1; i >= 0; i--) {
            int[] r = ranges.get(i);
            int fullStart = r[0], fullEnd = r[1], innerStart = r[2], innerEnd = r[3];
            builder.delete(innerEnd, fullEnd);
            builder.delete(fullStart, innerStart);
            int spanEnd = fullStart + (innerEnd - innerStart);
            if (spanEnd > fullStart) applier.apply(builder, fullStart, spanEnd);
        }
    }

    /**
     * Renders a WorkBuddy-inspired inline rounded table card with header toolbar (Copy + Expand)
     * and crisp hairline gridlines, directly inside the conversation stream.
     */
    static LinearLayout buildTableCard(Activity activity, MobileTheme theme, JSONObject table,
                                       Runnable onExpand, Runnable onCopied) {
        JSONArray columns = table.optJSONArray("columns");
        JSONArray rows = table.optJSONArray("rows");
        LinearLayout card = new LinearLayout(activity);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(theme.rounded(activity, theme.surface, 16, theme.border));
        card.setClipToOutline(true);
        LinearLayout.LayoutParams cardParams = new LinearLayout.LayoutParams(-1, -2);
        cardParams.topMargin = dp(activity, 8);
        cardParams.bottomMargin = dp(activity, 10);
        card.setLayoutParams(cardParams);

        // Header strip
        LinearLayout header = new LinearLayout(activity);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setBackgroundColor(theme.tableHead);
        header.setPadding(dp(activity, 14), dp(activity, 8), dp(activity, 8), dp(activity, 8));
        card.addView(header, new LinearLayout.LayoutParams(-1, -2));

        TextView title = new TextView(activity);
        String rawTitle = table.optString("title", "").trim();
        title.setText(rawTitle.isEmpty() ? "Table" : rawTitle);
        title.setTextSize(13);
        title.setTextColor(theme.note);
        title.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        title.setMaxLines(1);
        title.setEllipsize(TextUtils.TruncateAt.END);
        header.addView(title, new LinearLayout.LayoutParams(0, -2, 1));

        ImageButton copyBtn = cardIconAction(activity, theme, R.drawable.ic_copy, "Copy table", () -> {
            String markdown = toMarkdownTable(columns, rows);
            ClipboardManager cm = activity.getSystemService(ClipboardManager.class);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText(rawTitle.isEmpty() ? "Table" : rawTitle, markdown));
                if (onCopied != null) onCopied.run();
            }
        });
        header.addView(copyBtn);

        if (onExpand != null) {
            header.addView(cardIconAction(activity, theme, R.drawable.ic_expand, "Expand table", onExpand));
        }

        View headerDivider = new View(activity);
        headerDivider.setBackgroundColor(theme.grid);
        card.addView(headerDivider, new LinearLayout.LayoutParams(-1, Math.max(1, dp(activity, 1))));

        if (columns == null || rows == null || columns.length() == 0) {
            TextView empty = new TextView(activity);
            empty.setText("No table rows");
            empty.setTextSize(14);
            empty.setTextColor(theme.note);
            empty.setPadding(dp(activity, 14), dp(activity, 12), dp(activity, 14), dp(activity, 12));
            card.addView(empty);
            return card;
        }

        int colCount = columns.length();
        int[] colWidths = new int[colCount];
        int minCol = dp(activity, 92);
        int maxCol = dp(activity, 180);
        for (int c = 0; c < colCount; c++) {
            int maxChars = columns.optString(c).length();
            for (int r = 0; r < Math.min(rows.length(), 10); r++) {
                JSONArray row = rows.optJSONArray(r);
                if (row != null) maxChars = Math.max(maxChars, cellText(row, c).length());
            }
            colWidths[c] = Math.max(minCol, Math.min(maxCol, dp(activity, 26 + maxChars * 8)));
        }

        HorizontalScrollView scroll = new HorizontalScrollView(activity);
        scroll.setHorizontalScrollBarEnabled(false);
        LinearLayout gridLayout = new LinearLayout(activity);
        gridLayout.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(gridLayout);
        card.addView(scroll, new LinearLayout.LayoutParams(-1, -2));

        // Column header row
        gridLayout.addView(buildRow(activity, theme, columns, colWidths, true));

        int previewLimit = Math.min(rows.length(), 8);
        for (int r = 0; r < previewLimit; r++) {
            JSONArray row = rows.optJSONArray(r);
            if (row == null) continue;
            View divider = new View(activity);
            divider.setBackgroundColor(theme.grid);
            gridLayout.addView(divider, new LinearLayout.LayoutParams(-1, Math.max(1, dp(activity, 1))));
            gridLayout.addView(buildRow(activity, theme, row, colWidths, false));
        }

        if (rows.length() > previewLimit && onExpand != null) {
            View footerDivider = new View(activity);
            footerDivider.setBackgroundColor(theme.grid);
            card.addView(footerDivider, new LinearLayout.LayoutParams(-1, Math.max(1, dp(activity, 1))));
            TextView more = new TextView(activity);
            more.setText("View all " + rows.length() + " rows  ›");
            more.setTextSize(13);
            more.setTextColor(theme.accent);
            more.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
            more.setGravity(Gravity.CENTER);
            more.setPadding(dp(activity, 12), dp(activity, 10), dp(activity, 12), dp(activity, 10));
            more.setOnClickListener(v -> onExpand.run());
            card.addView(more, new LinearLayout.LayoutParams(-1, -2));
        }
        return card;
    }

    private static LinearLayout buildRow(Activity activity, MobileTheme theme, JSONArray cells,
                                         int[] colWidths, boolean header) {
        LinearLayout row = new LinearLayout(activity);
        row.setOrientation(LinearLayout.HORIZONTAL);
        for (int c = 0; c < colWidths.length; c++) {
            if (c > 0) {
                View vline = new View(activity);
                vline.setBackgroundColor(theme.grid);
                row.addView(vline, new LinearLayout.LayoutParams(Math.max(1, dp(activity, 1)), -1));
            }
            TextView cell = new TextView(activity);
            String value = header ? cells.optString(c) : cellText(cells, c);
            cell.setText(value.isEmpty() ? "—" : value);
            cell.setTextSize(header ? 12.5f : 13.5f);
            cell.setTextColor(header ? theme.muted : theme.ink);
            if (header) cell.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
            cell.setPadding(dp(activity, 12), dp(activity, 10), dp(activity, 12), dp(activity, 10));
            cell.setMaxLines(2);
            cell.setEllipsize(TextUtils.TruncateAt.END);
            row.addView(cell, new LinearLayout.LayoutParams(colWidths[c], -2));
        }
        return row;
    }

    private static ImageButton cardIconAction(Activity activity, MobileTheme theme, int res,
                                              String label, Runnable action) {
        ImageButton btn = new ImageButton(activity);
        btn.setContentDescription(label);
        btn.setImageResource(res);
        btn.setImageTintList(android.content.res.ColorStateList.valueOf(theme.note));
        btn.setScaleType(ImageView.ScaleType.CENTER_INSIDE);
        btn.setBackground(null);
        int pad = dp(activity, 7);
        btn.setPadding(pad, pad, pad, pad);
        btn.setOnClickListener(v -> action.run());
        btn.setLayoutParams(new LinearLayout.LayoutParams(dp(activity, 34), dp(activity, 34)));
        return btn;
    }

    static String cellText(JSONArray row, int column) {
        Object value = row.opt(column);
        if (value == null || value == JSONObject.NULL) return "";
        if (value instanceof Boolean) return Boolean.TRUE.equals(value) ? "Yes" : "No";
        return value.toString();
    }

    private static String toMarkdownTable(JSONArray columns, JSONArray rows) {
        if (columns == null || columns.length() == 0) return "";
        StringBuilder sb = new StringBuilder();
        sb.append("| ");
        for (int c = 0; c < columns.length(); c++) sb.append(columns.optString(c)).append(" | ");
        sb.append("\n| ");
        for (int c = 0; c < columns.length(); c++) sb.append("--- | ");
        for (int r = 0; rows != null && r < rows.length(); r++) {
            JSONArray row = rows.optJSONArray(r);
            if (row == null) continue;
            sb.append("\n| ");
            for (int c = 0; c < columns.length(); c++) sb.append(cellText(row, c)).append(" | ");
        }
        return sb.toString();
    }

    // =========================================================================
    // Typeless Card Block Parser & Renderers (inspired by ZimaOS-Blue)
    // =========================================================================

    interface RichTextBinder {
        void bind(TextView view, String segment, int segmentStartInBody);
    }

    private static final class TypelessState {
        final String prefixSig;
        final int trailingStart;
        final int childCount;

        TypelessState(String prefixSig, int trailingStart, int childCount) {
            this.prefixSig = prefixSig;
            this.trailingStart = trailingStart;
            this.childCount = childCount;
        }
    }

    static void renderTypelessContent(Activity activity, MobileTheme theme, LinearLayout container,
                                      String body, RichTextBinder textBinder, Runnable onCopied) {
        if (body == null || body.isEmpty()) {
            container.removeAllViews();
            container.setTag(null);
            return;
        }
        // Ultra-fast streaming path: if trailing text only grew and has no new block markers,
        // skip full-document block parsing completely.
        Object rawTag = container.getTag();
        if (rawTag instanceof TypelessState) {
            TypelessState prev = (TypelessState) rawTag;
            if (prev.trailingStart >= 0 && prev.trailingStart <= body.length()
                && container.getChildCount() == prev.childCount
                && prev.childCount > 0) {
                View last = container.getChildAt(prev.childCount - 1);
                if (last instanceof TextView) {
                    String tail = body.substring(prev.trailingStart);
                    if (!TypelessParser.hasBlockMarker(tail)) {
                        textBinder.bind((TextView) last, tail, prev.trailingStart);
                        return;
                    }
                }
            }
        }

        List<TypelessParser.TypelessBlock> blocks = TypelessParser.parseTypelessBlocks(body);
        int prefixCount = blocks.size();
        boolean trailingText = !blocks.isEmpty()
            && blocks.get(blocks.size() - 1).kind == TypelessParser.BlockKind.TEXT;
        if (trailingText) prefixCount--;

        String sig = TypelessParser.prefixSignature(blocks, prefixCount);
        if (trailingText && rawTag instanceof TypelessState) {
            TypelessState prev = (TypelessState) rawTag;
            if (sig.equals(prev.prefixSig) && container.getChildCount() == blocks.size()) {
                View last = container.getChildAt(blocks.size() - 1);
                if (last instanceof TextView) {
                    TypelessParser.TypelessBlock tb = blocks.get(blocks.size() - 1);
                    container.setTag(new TypelessState(sig, tb.sourceStart, blocks.size()));
                    textBinder.bind((TextView) last, tb.text, tb.sourceStart);
                    return;
                }
            }
        }

        container.removeAllViews();
        int trailingStart = -1;
        for (TypelessParser.TypelessBlock block : blocks) {
            switch (block.kind) {
                case CODE:
                    container.addView(buildCodeCard(activity, theme, block.meta, block.text, onCopied));
                    break;
                case TABLE:
                    JSONObject table = TypelessParser.parseMarkdownTable(block.text);
                    if (table != null) {
                        container.addView(buildTableCard(activity, theme, table, null, onCopied));
                    } else {
                        TextView tv = createBodyText(activity, theme);
                        textBinder.bind(tv, block.text, block.sourceStart);
                        container.addView(tv);
                    }
                    break;
                case CALLOUT:
                    container.addView(buildCalloutCard(activity, theme, block.meta, block.text, textBinder, block.sourceStart));
                    break;
                case CHECKLIST:
                    container.addView(buildChecklistCard(activity, theme, block.text));
                    break;
                case TEXT:
                default:
                    if (!block.text.trim().isEmpty()) {
                        TextView tv = createBodyText(activity, theme);
                        textBinder.bind(tv, block.text, block.sourceStart);
                        container.addView(tv);
                        trailingStart = block.sourceStart;
                    }
                    break;
            }
        }
        container.setTag(new TypelessState(sig, trailingText ? trailingStart : -1, container.getChildCount()));
    }

    private static TextView createBodyText(Activity activity, MobileTheme theme) {
        TextView tv = new TextView(activity);
        tv.setTextSize(16);
        tv.setTextColor(theme.ink);
        tv.setLinkTextColor(theme.accent);
        tv.setLineSpacing(dp(activity, 3), 1f);
        tv.setPadding(dp(activity, 1), 0, dp(activity, 1), 0);
        tv.setTextIsSelectable(true);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
        lp.topMargin = dp(activity, 2);
        lp.bottomMargin = dp(activity, 4);
        tv.setLayoutParams(lp);
        return tv;
    }

    static LinearLayout buildCodeCard(Activity activity, MobileTheme theme, String lang,
                                              String code, Runnable onCopied) {
        LinearLayout card = new LinearLayout(activity);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(theme.rounded(activity, theme.surface, 14, theme.border));
        card.setClipToOutline(true);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
        lp.topMargin = dp(activity, 6);
        lp.bottomMargin = dp(activity, 8);
        card.setLayoutParams(lp);

        LinearLayout header = new LinearLayout(activity);
        header.setGravity(Gravity.CENTER_VERTICAL);
        header.setBackgroundColor(theme.tableHead);
        header.setPadding(dp(activity, 14), dp(activity, 6), dp(activity, 8), dp(activity, 6));
        card.addView(header, new LinearLayout.LayoutParams(-1, -2));

        TextView langLabel = new TextView(activity);
        langLabel.setText(lang == null || lang.isEmpty() ? "Code" : lang);
        langLabel.setTextSize(12);
        langLabel.setTextColor(theme.note);
        langLabel.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
        header.addView(langLabel, new LinearLayout.LayoutParams(0, -2, 1));

        header.addView(cardIconAction(activity, theme, R.drawable.ic_copy, "Copy code", () -> {
            ClipboardManager cm = activity.getSystemService(ClipboardManager.class);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText(lang == null || lang.isEmpty() ? "Code" : lang, code));
                if (onCopied != null) onCopied.run();
            }
        }));

        HorizontalScrollView scroll = new HorizontalScrollView(activity);
        scroll.setHorizontalScrollBarEnabled(false);
        scroll.setBackgroundColor(theme.surfaceAlt);
        TextView codeView = new TextView(activity);
        codeView.setText(code);
        codeView.setTypeface(Typeface.MONOSPACE);
        codeView.setTextSize(13);
        codeView.setTextColor(theme.ink);
        codeView.setTextIsSelectable(true);
        codeView.setPadding(dp(activity, 14), dp(activity, 12), dp(activity, 14), dp(activity, 12));
        codeView.setLineSpacing(dp(activity, 2), 1f);
        scroll.addView(codeView);
        card.addView(scroll, new LinearLayout.LayoutParams(-1, -2));
        return card;
    }

    private static LinearLayout buildCalloutCard(Activity activity, MobileTheme theme, String badge,
                                                 String content, RichTextBinder binder, int startInBody) {
        boolean warn = "WARNING".equalsIgnoreCase(badge) || "CAUTION".equalsIgnoreCase(badge);
        int stripeColor = warn ? 0xffd97706 : theme.accent;

        LinearLayout card = new LinearLayout(activity);
        card.setOrientation(LinearLayout.HORIZONTAL);
        card.setBackground(theme.rounded(activity, theme.surfaceAlt, 12, theme.border));
        card.setClipToOutline(true);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
        lp.topMargin = dp(activity, 6);
        lp.bottomMargin = dp(activity, 8);
        card.setLayoutParams(lp);

        View stripe = new View(activity);
        stripe.setBackgroundColor(stripeColor);
        card.addView(stripe, new LinearLayout.LayoutParams(dp(activity, 4), -1));

        LinearLayout inner = new LinearLayout(activity);
        inner.setOrientation(LinearLayout.VERTICAL);
        inner.setPadding(dp(activity, 12), dp(activity, 10), dp(activity, 12), dp(activity, 10));
        card.addView(inner, new LinearLayout.LayoutParams(0, -2, 1));

        if (badge != null && !badge.isEmpty()) {
            TextView tag = new TextView(activity);
            tag.setText(badge.toUpperCase());
            tag.setTextSize(11);
            tag.setTextColor(stripeColor);
            tag.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
            tag.setPadding(0, 0, 0, dp(activity, 4));
            inner.addView(tag);
        }

        TextView bodyView = new TextView(activity);
        bodyView.setTextSize(14.5f);
        bodyView.setTextColor(theme.ink);
        bodyView.setLinkTextColor(theme.accent);
        bodyView.setLineSpacing(dp(activity, 2), 1f);
        bodyView.setTextIsSelectable(true);
        binder.bind(bodyView, content, startInBody);
        inner.addView(bodyView);
        return card;
    }

    private static LinearLayout buildChecklistCard(Activity activity, MobileTheme theme, String raw) {
        LinearLayout card = new LinearLayout(activity);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(theme.rounded(activity, theme.surface, 14, theme.border));
        card.setPadding(dp(activity, 14), dp(activity, 10), dp(activity, 14), dp(activity, 10));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
        lp.topMargin = dp(activity, 6);
        lp.bottomMargin = dp(activity, 8);
        card.setLayoutParams(lp);

        for (TypelessParser.ChecklistItem item : TypelessParser.parseChecklistItems(raw)) {
            boolean checked = item.checked;
            String label = item.label;

            LinearLayout row = new LinearLayout(activity);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setPadding(0, dp(activity, 4), 0, dp(activity, 4));

            TextView mark = new TextView(activity);
            mark.setText(checked ? "✓" : "");
            mark.setTextSize(12);
            mark.setTextColor(0xffffffff);
            mark.setGravity(Gravity.CENTER);
            mark.setTypeface(Typeface.DEFAULT_BOLD);
            mark.setBackground(theme.rounded(activity,
                checked ? theme.accent : theme.surfaceAlt, 6, checked ? theme.accent : theme.border));
            LinearLayout.LayoutParams markLp = new LinearLayout.LayoutParams(dp(activity, 20), dp(activity, 20));
            markLp.setMarginEnd(dp(activity, 10));
            row.addView(mark, markLp);

            TextView itemText = new TextView(activity);
            itemText.setText(formatInlineMarkdown(new SpannableStringBuilder(label), theme));
            itemText.setTextSize(14.5f);
            itemText.setTextColor(checked ? theme.note : theme.ink);
            row.addView(itemText, new LinearLayout.LayoutParams(0, -2, 1));
            card.addView(row);
        }
        return card;
    }
}
