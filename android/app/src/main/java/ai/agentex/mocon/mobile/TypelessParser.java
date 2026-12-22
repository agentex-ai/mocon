package ai.agentex.mocon.mobile;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** Pure-Java parser for Typeless Card markdown blocks and streaming fast-path checks. */
final class TypelessParser {
    enum BlockKind { TEXT, CODE, TABLE, CALLOUT, CHECKLIST }

    static final class TypelessBlock {
        final BlockKind kind;
        final String text;
        final String meta;
        final int sourceStart;

        TypelessBlock(BlockKind kind, String text, String meta, int sourceStart) {
            this.kind = kind;
            this.text = text;
            this.meta = meta;
            this.sourceStart = sourceStart;
        }
    }

    static final class ChecklistItem {
        final boolean checked;
        final String label;

        ChecklistItem(boolean checked, String label) {
            this.checked = checked;
            this.label = label;
        }
    }

    private TypelessParser() { }

    static boolean hasBlockMarker(String tail) {
        if (tail == null || tail.isEmpty()) return false;
        return tail.contains("```") || tail.contains("\n|") || tail.contains("\n>")
            || tail.contains("\n- [") || tail.contains("\n* [");
    }

    static String prefixSignature(List<TypelessBlock> blocks, int prefixCount) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < prefixCount; i++) {
            TypelessBlock b = blocks.get(i);
            sb.append(b.kind.ordinal()).append(':').append(b.text.hashCode()).append(';');
        }
        return sb.toString();
    }

    static List<TypelessBlock> parseTypelessBlocks(String body) {
        List<TypelessBlock> blocks = new ArrayList<>();
        if (body == null || body.isEmpty()) return blocks;
        String[] lines = body.split("\n", -1);
        StringBuilder textBuf = new StringBuilder();
        int textStart = 0;
        int cursor = 0;

        int i = 0;
        while (i < lines.length) {
            String line = lines[i];
            int lineStart = cursor;
            String trimmed = line.trim();

            // 1. Fenced code block (including unclosed block during streaming)
            if (trimmed.startsWith("```")) {
                flushTextBlock(blocks, textBuf, textStart);
                String lang = trimmed.substring(3).trim();
                StringBuilder codeBuf = new StringBuilder();
                i++;
                cursor += line.length() + 1;
                while (i < lines.length && !lines[i].trim().startsWith("```")) {
                    if (codeBuf.length() > 0) codeBuf.append('\n');
                    codeBuf.append(lines[i]);
                    cursor += lines[i].length() + 1;
                    i++;
                }
                if (i < lines.length && lines[i].trim().startsWith("```")) {
                    cursor += lines[i].length() + 1;
                    i++;
                }
                blocks.add(new TypelessBlock(BlockKind.CODE, codeBuf.toString(), lang, lineStart));
                textStart = cursor;
                continue;
            }

            // 2. Markdown table block (header | row + separator |---|)
            if (isTableRow(trimmed) && i + 1 < lines.length && isTableSeparator(lines[i + 1].trim())) {
                flushTextBlock(blocks, textBuf, textStart);
                StringBuilder tableBuf = new StringBuilder();
                while (i < lines.length && isTableRow(lines[i].trim())) {
                    if (tableBuf.length() > 0) tableBuf.append('\n');
                    tableBuf.append(lines[i]);
                    cursor += lines[i].length() + 1;
                    i++;
                }
                blocks.add(new TypelessBlock(BlockKind.TABLE, tableBuf.toString(), "", lineStart));
                textStart = cursor;
                continue;
            }

            // 3. Callout / Blockquote (> ...)
            if (trimmed.startsWith(">")) {
                flushTextBlock(blocks, textBuf, textStart);
                StringBuilder quoteBuf = new StringBuilder();
                String badge = "";
                while (i < lines.length && lines[i].trim().startsWith(">")) {
                    String q = lines[i].trim().substring(1).trim();
                    if (quoteBuf.length() == 0 && badge.isEmpty() && q.startsWith("[!") && q.contains("]")) {
                        int close = q.indexOf(']');
                        badge = q.substring(2, close).trim();
                        q = q.substring(close + 1).trim();
                    }
                    if (!q.isEmpty()) {
                        if (quoteBuf.length() > 0) quoteBuf.append('\n');
                        quoteBuf.append(q);
                    }
                    cursor += lines[i].length() + 1;
                    i++;
                }
                blocks.add(new TypelessBlock(BlockKind.CALLOUT, quoteBuf.toString(), badge, lineStart));
                textStart = cursor;
                continue;
            }

            // 4. Checklist block (- [ ] or - [x], at least 1 line)
            if (isChecklistLine(trimmed)) {
                flushTextBlock(blocks, textBuf, textStart);
                StringBuilder checkBuf = new StringBuilder();
                while (i < lines.length && isChecklistLine(lines[i].trim())) {
                    if (checkBuf.length() > 0) checkBuf.append('\n');
                    checkBuf.append(lines[i].trim());
                    cursor += lines[i].length() + 1;
                    i++;
                }
                blocks.add(new TypelessBlock(BlockKind.CHECKLIST, checkBuf.toString(), "", lineStart));
                textStart = cursor;
                continue;
            }

            if (textBuf.length() == 0) textStart = lineStart;
            else textBuf.append('\n');
            textBuf.append(line);
            cursor += line.length() + 1;
            i++;
        }
        flushTextBlock(blocks, textBuf, textStart);
        return blocks;
    }

    private static void flushTextBlock(List<TypelessBlock> blocks, StringBuilder buf, int start) {
        if (buf.length() == 0) return;
        blocks.add(new TypelessBlock(BlockKind.TEXT, buf.toString(), "", start));
        buf.setLength(0);
    }

    static boolean isTableRow(String trimmed) {
        return trimmed.startsWith("|") && trimmed.endsWith("|") && trimmed.length() >= 3;
    }

    static boolean isTableSeparator(String trimmed) {
        if (!isTableRow(trimmed)) return false;
        String inner = trimmed.substring(1, trimmed.length() - 1).trim();
        return !inner.isEmpty() && inner.matches("[\\s|:-]+") && inner.contains("-");
    }

    static boolean isChecklistLine(String trimmed) {
        if (trimmed.length() < 5) return false;
        char bullet = trimmed.charAt(0);
        if (bullet != '-' && bullet != '*') return false;
        if (trimmed.charAt(1) != ' ' || trimmed.charAt(2) != '[' || trimmed.charAt(4) != ']') return false;
        char mark = trimmed.charAt(3);
        if (mark != ' ' && mark != 'x' && mark != 'X') return false;
        return trimmed.length() == 5 || trimmed.charAt(5) == ' ';
    }

    static List<ChecklistItem> parseChecklistItems(String raw) {
        List<ChecklistItem> items = new ArrayList<>();
        if (raw == null || raw.isEmpty()) return items;
        String[] lines = raw.split("\n");
        for (String line : lines) {
            String t = line.trim();
            if (t.isEmpty()) continue;
            boolean checked = t.startsWith("- [x]") || t.startsWith("- [X]")
                || t.startsWith("* [x]") || t.startsWith("* [X]");
            String label = t.length() > 6 ? t.substring(6).trim() : "";
            items.add(new ChecklistItem(checked, label));
        }
        return items;
    }

    static JSONObject parseMarkdownTable(String raw) {
        try {
            if (raw == null || raw.isEmpty()) return null;
            String[] lines = raw.split("\n");
            if (lines.length < 2) return null;
            JSONArray cols = splitPipeRow(lines[0]);
            if (cols.length() == 0) return null;
            JSONArray rows = new JSONArray();
            for (int r = 2; r < lines.length; r++) {
                JSONArray row = splitPipeRow(lines[r]);
                if (row.length() > 0) rows.put(row);
            }
            JSONObject obj = new JSONObject();
            obj.put("title", "Table");
            obj.put("columns", cols);
            obj.put("rows", rows);
            return obj;
        } catch (Exception ignored) {
            return null;
        }
    }

    static JSONArray splitPipeRow(String line) {
        JSONArray arr = new JSONArray();
        String t = line.trim();
        if (t.startsWith("|")) t = t.substring(1);
        if (t.endsWith("|")) t = t.substring(0, t.length() - 1);
        for (String cell : t.split("\\|", -1)) {
            arr.put(cell.trim());
        }
        return arr;
    }
}
