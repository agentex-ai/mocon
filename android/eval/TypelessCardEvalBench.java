package ai.agentex.mocon.mobile;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.FileWriter;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Eval & Benchmark suite for Typeless Card parsing, streaming fast-path, and edge cases.
 * Runs on host JDK against android.jar (zero Android View dependencies).
 */
public final class TypelessCardEvalBench {

    private interface EvalFn {
        void run() throws Exception;
    }

    private static final class EvalCase {
        final String category;
        final String name;
        final EvalFn fn;

        EvalCase(String category, String name, EvalFn fn) {
            this.category = category;
            this.name = name;
            this.fn = fn;
        }
    }

    private static final class BenchResult {
        final String name;
        final int payloadBytes;
        final int iterations;
        final double opsPerSec;
        final double meanUs;
        final double p50Us;
        final double p95Us;
        final double p99Us;
        final String note;

        BenchResult(String name, int payloadBytes, int iterations, double opsPerSec,
                    double meanUs, double p50Us, double p95Us, double p99Us, String note) {
            this.name = name;
            this.payloadBytes = payloadBytes;
            this.iterations = iterations;
            this.opsPerSec = opsPerSec;
            this.meanUs = meanUs;
            this.p50Us = p50Us;
            this.p95Us = p95Us;
            this.p99Us = p99Us;
            this.note = note;
        }
    }

    public static void main(String[] args) throws Exception {
        String jsonOut = null;
        for (int i = 0; i < args.length - 1; i++) {
            if ("--json".equals(args[i])) jsonOut = args[i + 1];
        }

        List<EvalCase> cases = buildEvalCases();
        int passed = 0;
        int failed = 0;
        JSONArray evalJson = new JSONArray();

        System.out.println("=== Typeless Card Eval Suite (" + cases.size() + " cases) ===");
        for (EvalCase c : cases) {
            long t0 = System.nanoTime();
            String err = null;
            try {
                c.fn.run();
                passed++;
            } catch (Throwable t) {
                failed++;
                err = t.getMessage() == null ? t.toString() : t.getMessage();
            }
            double us = (System.nanoTime() - t0) / 1000.0;
            String status = err == null ? "PASS" : "FAIL";
            System.out.printf("  [%s] %-14s %-34s (%.1f us)%s%n",
                status, c.category, c.name, us, err == null ? "" : " -> " + err);

            JSONObject row = new JSONObject();
            row.put("category", c.category);
            row.put("name", c.name);
            row.put("status", status);
            row.put("duration_us", us);
            if (err != null) row.put("error", err);
            evalJson.put(row);
        }

        System.out.printf("%nEval Summary: %d/%d passed, %d failed%n%n", passed, cases.size(), failed);

        System.out.println("=== Typeless Card Benchmark Suite ===");
        List<BenchResult> benches = runBenchmarks();
        JSONArray benchJson = new JSONArray();
        for (BenchResult b : benches) {
            System.out.printf("  %-22s bytes=%-6d iters=%-5d ops/s=%8.0f  mean=%6.1fus  p50=%6.1fus  p95=%6.1fus  p99=%6.1fus%s%n",
                b.name, b.payloadBytes, b.iterations, b.opsPerSec, b.meanUs, b.p50Us, b.p95Us, b.p99Us,
                b.note.isEmpty() ? "" : "  [" + b.note + "]");
            JSONObject obj = new JSONObject();
            obj.put("name", b.name);
            obj.put("payload_bytes", b.payloadBytes);
            obj.put("iterations", b.iterations);
            obj.put("ops_per_sec", b.opsPerSec);
            obj.put("mean_us", b.meanUs);
            obj.put("p50_us", b.p50Us);
            obj.put("p95_us", b.p95Us);
            obj.put("p99_us", b.p99Us);
            if (!b.note.isEmpty()) obj.put("note", b.note);
            benchJson.put(obj);
        }

        if (jsonOut != null) {
            JSONObject report = new JSONObject();
            report.put("total", cases.size());
            report.put("passed", passed);
            report.put("failed", failed);
            report.put("evals", evalJson);
            report.put("benchmarks", benchJson);
            try (FileWriter fw = new FileWriter(jsonOut, StandardCharsets.UTF_8)) {
                fw.write(report.toString(2));
            }
            System.out.println("\nSaved JSON report: " + jsonOut);
        }

        if (failed > 0) System.exit(1);
    }

    // -------------------------------------------------------------------------
    // Eval Cases
    // -------------------------------------------------------------------------

    private static List<EvalCase> buildEvalCases() {
        List<EvalCase> list = new ArrayList<>();

        // 1. Code Card
        list.add(new EvalCase("CodeCard", "code_closed_with_lang", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                "```python\ndef hello():\n    return 42\n```");
            assertEq(1, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.CODE, b.get(0).kind);
            assertEq("python", b.get(0).meta, "lang");
            assertEq("def hello():\n    return 42", b.get(0).text, "code text");
        }));

        list.add(new EvalCase("CodeCard", "code_closed_no_lang", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                "```\necho hi\n```");
            assertEq(1, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.CODE, b.get(0).kind);
            assertEq("", b.get(0).meta, "empty lang");
            assertEq("echo hi", b.get(0).text, "code text");
        }));

        list.add(new EvalCase("CodeCard", "code_unclosed_streaming", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                "Running:\n```bash\nadb devices\nadb shell");
            assertEq(2, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.TEXT, b.get(0).kind);
            assertKind(TypelessParser.BlockKind.CODE, b.get(1).kind);
            assertEq("bash", b.get(1).meta, "lang");
            assertEq("adb devices\nadb shell", b.get(1).text, "streaming code");
        }));

        list.add(new EvalCase("CodeCard", "code_shields_nested_markdown", () -> {
            String md = "```markdown\n| A | B |\n|---|---|\n| 1 | 2 |\n> [!NOTE] inside code\n- [ ] task\n```";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(md);
            assertEq(1, b.size(), "must stay single CODE block");
            assertKind(TypelessParser.BlockKind.CODE, b.get(0).kind);
            assertTrue(b.get(0).text.contains("> [!NOTE] inside code"), "preserved quote");
            assertTrue(b.get(0).text.contains("- [ ] task"), "preserved checklist");
        }));

        list.add(new EvalCase("CodeCard", "code_indented_fence", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                "  ```rust\nfn main() {}\n  ```");
            assertEq(1, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.CODE, b.get(0).kind);
            assertEq("rust", b.get(0).meta, "lang");
        }));

        list.add(new EvalCase("CodeCard", "code_empty_block", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks("```json\n```");
            assertEq(1, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.CODE, b.get(0).kind);
            assertEq("", b.get(0).text, "empty code");
        }));

        list.add(new EvalCase("CodeCard", "code_crlf_endings", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                "```sh\r\nls -la\r\n```");
            assertEq(1, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.CODE, b.get(0).kind);
            assertEq("sh", b.get(0).meta, "lang");
        }));

        // 2. Table Card
        list.add(new EvalCase("TableCard", "table_standard_2col", () -> {
            String raw = "| 模型 | 速度 |\n| --- | --- |\n| Qwen3.5-0.8B | 27 tok/s |\n| Qwen3.5-2B | 11 tok/s |";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            assertEq(1, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.TABLE, b.get(0).kind);
            JSONObject t = TypelessParser.parseMarkdownTable(b.get(0).text);
            assertTrue(t != null, "parsed table");
            assertEq(2, t.getJSONArray("columns").length(), "cols");
            assertEq(2, t.getJSONArray("rows").length(), "rows");
            assertEq("Qwen3.5-0.8B", t.getJSONArray("rows").getJSONArray(0).getString(0), "cell 0,0");
            assertEq("27 tok/s", t.getJSONArray("rows").getJSONArray(0).getString(1), "cell 0,1");
        }));

        list.add(new EvalCase("TableCard", "table_alignment_colons", () -> {
            String raw = "| Left | Center | Right |\n| :--- | :---: | ---: |\n| a | b | c |";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            assertEq(1, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.TABLE, b.get(0).kind);
            JSONObject t = TypelessParser.parseMarkdownTable(b.get(0).text);
            assertEq(3, t.getJSONArray("columns").length(), "cols");
            assertEq(1, t.getJSONArray("rows").length(), "rows");
        }));

        list.add(new EvalCase("TableCard", "table_cjk_and_units", () -> {
            String raw = "| 阶段 | 延迟 (ms) | 状态 |\n|---|---|---|\n| Prefill | 45.2 | 通过 |\n| Decode | 36.8 | 通过 |";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            assertKind(TypelessParser.BlockKind.TABLE, b.get(0).kind);
            JSONObject t = TypelessParser.parseMarkdownTable(b.get(0).text);
            assertEq("阶段", t.getJSONArray("columns").getString(0), "col 0");
            assertEq("通过", t.getJSONArray("rows").getJSONArray(1).getString(2), "cell 1,2");
        }));

        list.add(new EvalCase("TableCard", "table_negative_no_separator", () -> {
            String raw = "| not | a table |\n| just | pipes |";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            assertEq(1, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.TEXT, b.get(0).kind);
        }));

        list.add(new EvalCase("TableCard", "table_streaming_header_only", () -> {
            String raw = "| Name | Score |\n| --- | --- |";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            assertEq(1, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.TABLE, b.get(0).kind);
            JSONObject t = TypelessParser.parseMarkdownTable(b.get(0).text);
            assertEq(2, t.getJSONArray("columns").length(), "cols");
            assertEq(0, t.getJSONArray("rows").length(), "0 rows while streaming");
        }));

        list.add(new EvalCase("TableCard", "table_uneven_columns", () -> {
            String raw = "| A | B | C |\n|---|---|---|\n| 1 | 2 |\n| 1 | 2 | 3 | 4 |";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            JSONObject t = TypelessParser.parseMarkdownTable(b.get(0).text);
            assertEq(2, t.getJSONArray("rows").length(), "2 rows");
            assertEq(2, t.getJSONArray("rows").getJSONArray(0).length(), "short row");
            assertEq(4, t.getJSONArray("rows").getJSONArray(1).length(), "long row");
        }));

        list.add(new EvalCase("TableCard", "table_followed_by_text", () -> {
            String raw = "| K | V |\n|---|---|\n| x | 1 |\nSummary complete.";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            assertEq(2, b.size(), "table + trailing text");
            assertKind(TypelessParser.BlockKind.TABLE, b.get(0).kind);
            assertKind(TypelessParser.BlockKind.TEXT, b.get(1).kind);
            assertEq("Summary complete.", b.get(1).text, "trailing text");
        }));

        list.add(new EvalCase("TableCard", "table_negative_bad_separator", () -> {
            String raw = "| A | B |\n| --- | x |\n| 1 | 2 |";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            assertEq(1, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.TEXT, b.get(0).kind);
        }));

        // 3. Callout Card
        list.add(new EvalCase("CalloutCard", "callout_note_badge", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                "> [!NOTE] Local model runs offline.");
            assertEq(1, b.size(), "block count");
            assertKind(TypelessParser.BlockKind.CALLOUT, b.get(0).kind);
            assertEq("NOTE", b.get(0).meta, "badge");
            assertEq("Local model runs offline.", b.get(0).text, "body");
        }));

        list.add(new EvalCase("CalloutCard", "callout_tip_multiline", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                "> [!TIP]\n> Line one\n> Line two");
            assertKind(TypelessParser.BlockKind.CALLOUT, b.get(0).kind);
            assertEq("TIP", b.get(0).meta, "badge");
            assertEq("Line one\nLine two", b.get(0).text, "multiline body");
        }));

        list.add(new EvalCase("CalloutCard", "callout_all_alert_badges", () -> {
            for (String badge : new String[]{"IMPORTANT", "WARNING", "CAUTION"}) {
                List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                    "> [!" + badge + "] Check " + badge);
                assertKind(TypelessParser.BlockKind.CALLOUT, b.get(0).kind);
                assertEq(badge, b.get(0).meta, "badge " + badge);
            }
        }));

        list.add(new EvalCase("CalloutCard", "callout_plain_blockquote", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                "> A plain quote without badge");
            assertKind(TypelessParser.BlockKind.CALLOUT, b.get(0).kind);
            assertEq("", b.get(0).meta, "empty badge");
            assertEq("A plain quote without badge", b.get(0).text, "quote text");
        }));

        list.add(new EvalCase("CalloutCard", "callout_blank_separator_line", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                "> First\n>\n> Second");
            assertKind(TypelessParser.BlockKind.CALLOUT, b.get(0).kind);
            assertEq("First\nSecond", b.get(0).text, "skips blank quote line");
        }));

        list.add(new EvalCase("CalloutCard", "callout_chinese_inline", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                "> [!WARNING] 请先备份 **config.json** 再继续");
            assertKind(TypelessParser.BlockKind.CALLOUT, b.get(0).kind);
            assertEq("WARNING", b.get(0).meta, "badge");
            assertTrue(b.get(0).text.contains("**config.json**"), "inline preserved");
        }));

        list.add(new EvalCase("CalloutCard", "callout_adjacent_text", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(
                "Intro\n> [!NOTE] Tip\nOutro");
            assertEq(3, b.size(), "3 blocks");
            assertKind(TypelessParser.BlockKind.TEXT, b.get(0).kind);
            assertKind(TypelessParser.BlockKind.CALLOUT, b.get(1).kind);
            assertKind(TypelessParser.BlockKind.TEXT, b.get(2).kind);
        }));

        // 4. Checklist Card
        list.add(new EvalCase("ChecklistCard", "checklist_mixed_dash_star", () -> {
            String raw = "- [ ] Todo 1\n- [x] Done 2\n- [X] Done 3\n* [ ] Todo 4\n* [x] Done 5";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            assertEq(1, b.size(), "single checklist block");
            assertKind(TypelessParser.BlockKind.CHECKLIST, b.get(0).kind);
            List<TypelessParser.ChecklistItem> items = TypelessParser.parseChecklistItems(b.get(0).text);
            assertEq(5, items.size(), "5 items");
            assertTrue(!items.get(0).checked && "Todo 1".equals(items.get(0).label), "item 0");
            assertTrue(items.get(1).checked && "Done 2".equals(items.get(1).label), "item 1");
            assertTrue(items.get(2).checked && "Done 3".equals(items.get(2).label), "item 2");
            assertTrue(!items.get(3).checked && "Todo 4".equals(items.get(3).label), "item 3");
            assertTrue(items.get(4).checked && "Done 5".equals(items.get(4).label), "item 4");
        }));

        list.add(new EvalCase("ChecklistCard", "checklist_splits_from_plain_bullet", () -> {
            String raw = "- [ ] Task A\n- [x] Task B\n- Normal bullet";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            assertEq(2, b.size(), "checklist + text");
            assertKind(TypelessParser.BlockKind.CHECKLIST, b.get(0).kind);
            assertKind(TypelessParser.BlockKind.TEXT, b.get(1).kind);
            assertEq("- Normal bullet", b.get(1).text, "plain bullet");
        }));

        list.add(new EvalCase("ChecklistCard", "checklist_negative_malformed", () -> {
            String raw = "- [] no space\n- [y] invalid";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            assertEq(1, b.size(), "1 block");
            assertKind(TypelessParser.BlockKind.TEXT, b.get(0).kind);
        }));

        list.add(new EvalCase("ChecklistCard", "checklist_single_item", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks("- [ ] Only item");
            assertEq(1, b.size(), "1 block");
            assertKind(TypelessParser.BlockKind.CHECKLIST, b.get(0).kind);
        }));

        list.add(new EvalCase("ChecklistCard", "checklist_chinese_labels", () -> {
            String raw = "- [x] 完成 KleidiAI 编译\n- [ ] 真机验证";
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(raw);
            List<TypelessParser.ChecklistItem> items = TypelessParser.parseChecklistItems(b.get(0).text);
            assertEq(2, items.size(), "2 items");
            assertTrue(items.get(0).checked, "checked");
            assertEq("完成 KleidiAI 编译", items.get(0).label, "zh label 0");
            assertEq("真机验证", items.get(1).label, "zh label 1");
        }));

        list.add(new EvalCase("ChecklistCard", "checklist_empty_label", () -> {
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks("- [ ] ");
            // Note: split/trim in line parsing keeps "- [ ]" or "- [ ] "
            assertKind(TypelessParser.BlockKind.CHECKLIST, b.get(0).kind);
            List<TypelessParser.ChecklistItem> items = TypelessParser.parseChecklistItems(b.get(0).text);
            assertEq(1, items.size(), "1 item");
            assertEq("", items.get(0).label, "empty label");
        }));

        // 5. Mixed & Streaming
        list.add(new EvalCase("MixedStream", "mixed_all_5_blocks", () -> {
            String doc = buildMediumMultiCardDoc();
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(doc);
            assertEq(6, b.size(), "TEXT + CALLOUT + CODE + TABLE + CHECKLIST + TEXT");
            assertKind(TypelessParser.BlockKind.TEXT, b.get(0).kind);
            assertKind(TypelessParser.BlockKind.CALLOUT, b.get(1).kind);
            assertKind(TypelessParser.BlockKind.CODE, b.get(2).kind);
            assertKind(TypelessParser.BlockKind.TABLE, b.get(3).kind);
            assertKind(TypelessParser.BlockKind.CHECKLIST, b.get(4).kind);
            assertKind(TypelessParser.BlockKind.TEXT, b.get(5).kind);
        }));

        list.add(new EvalCase("MixedStream", "streaming_prefix_signature_stable", () -> {
            String prefix = "Intro\n> [!NOTE] Ready\n```sh\necho ok\n```\n";
            String[] chunks = { "Final", "Finalizing", "Finalizing answer with **details**." };
            String firstSig = null;
            for (String tail : chunks) {
                List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(prefix + tail);
                assertEq(4, b.size(), "4 blocks");
                assertKind(TypelessParser.BlockKind.TEXT, b.get(3).kind);
                String sig = TypelessParser.prefixSignature(b, 3);
                if (firstSig == null) firstSig = sig;
                else assertEq(firstSig, sig, "prefixSignature must stay identical during trailing stream");
            }
        }));

        list.add(new EvalCase("MixedStream", "streaming_fastpath_hasBlockMarker", () -> {
            assertTrue(!TypelessParser.hasBlockMarker("Plain prose **bold** `inline`."), "prose should hit fast-path");
            assertTrue(TypelessParser.hasBlockMarker("Wait\n```python"), "fence triggers full parse");
            assertTrue(TypelessParser.hasBlockMarker("Table:\n| a | b |"), "pipe triggers full parse");
            assertTrue(TypelessParser.hasBlockMarker("Note:\n> hello"), "quote triggers full parse");
            assertTrue(TypelessParser.hasBlockMarker("Todo:\n- [ ] x"), "dash checklist triggers full parse");
            assertTrue(TypelessParser.hasBlockMarker("Todo:\n* [x] x"), "star checklist triggers full parse");
        }));

        // 6. Edge & Adversarial
        list.add(new EvalCase("Edge", "empty_and_null_safe", () -> {
            assertEq(0, TypelessParser.parseTypelessBlocks(null).size(), "null");
            assertEq(0, TypelessParser.parseTypelessBlocks("").size(), "empty");
            assertTrue(TypelessParser.parseMarkdownTable(null) == null, "null table");
            assertTrue(TypelessParser.parseMarkdownTable("| onlyone |") == null, "1-line table");
        }));

        list.add(new EvalCase("Edge", "large_200_row_table", () -> {
            StringBuilder sb = new StringBuilder("| ID | Value | Status |\n|---|---|---|\n");
            for (int r = 0; r < 200; r++) {
                sb.append("| ").append(r).append(" | val_").append(r).append(" | ok |\n");
            }
            List<TypelessParser.TypelessBlock> b = TypelessParser.parseTypelessBlocks(sb.toString());
            assertEq(1, b.size(), "single table block");
            assertKind(TypelessParser.BlockKind.TABLE, b.get(0).kind);
            JSONObject t = TypelessParser.parseMarkdownTable(b.get(0).text);
            assertEq(200, t.getJSONArray("rows").length(), "200 rows parsed");
        }));

        return list;
    }

    // -------------------------------------------------------------------------
    // Benchmarks
    // -------------------------------------------------------------------------

    private static List<BenchResult> runBenchmarks() {
        List<BenchResult> out = new ArrayList<>();

        String shortDoc = "已完成本地模型切换，当前使用 **Qwen3.5-0.8B-Q4_K_M**，在 Pixel 7 Pro 上 decode 速度约 `27 tok/s`。";
        String medDoc = buildMediumMultiCardDoc();
        String largeDoc = buildLargeReportDoc();

        out.add(benchParse("short_prose", shortDoc, 300, 3000));
        out.add(benchParse("medium_multicard", medDoc, 200, 2000));
        out.add(benchParse("large_report_18kb", largeDoc, 50, 400));
        out.add(benchStreamingSimulation("stream_100_frames", medDoc, 20, 150));

        return out;
    }

    private static BenchResult benchParse(String name, String doc, int warmup, int iters) {
        int sink = 0;
        for (int i = 0; i < warmup; i++) {
            sink += evalOnce(doc);
        }
        double[] samplesUs = new double[iters];
        long totalStart = System.nanoTime();
        for (int i = 0; i < iters; i++) {
            long t0 = System.nanoTime();
            sink += evalOnce(doc);
            samplesUs[i] = (System.nanoTime() - t0) / 1000.0;
        }
        long totalNs = System.nanoTime() - totalStart;
        if (sink == -1) System.out.print("");
        return summarizeBench(name, doc.getBytes(StandardCharsets.UTF_8).length, iters, samplesUs, totalNs, "");
    }

    private static BenchResult benchStreamingSimulation(String name, String fullDoc, int warmup, int iters) {
        final int frames = 100;
        int len = fullDoc.length();
        String[] prefixes = new String[frames];
        for (int f = 0; f < frames; f++) {
            int end = Math.max(1, (int) Math.ceil((f + 1) * (len / (double) frames)));
            prefixes[f] = fullDoc.substring(0, Math.min(len, end));
        }

        int skippedTotal = 0;
        for (int w = 0; w < warmup; w++) {
            simulateStreamPass(prefixes);
        }

        double[] samplesUs = new double[iters];
        long totalStart = System.nanoTime();
        for (int i = 0; i < iters; i++) {
            long t0 = System.nanoTime();
            skippedTotal += simulateStreamPass(prefixes);
            samplesUs[i] = (System.nanoTime() - t0) / 1000.0;
        }
        long totalNs = System.nanoTime() - totalStart;
        double skipPct = (skippedTotal * 100.0) / (iters * frames);
        String note = String.format("fast-path skip=%.1f%%", skipPct);
        return summarizeBench(name, fullDoc.getBytes(StandardCharsets.UTF_8).length, iters, samplesUs, totalNs, note);
    }

    private static int simulateStreamPass(String[] prefixes) {
        int skipped = 0;
        int trailingStart = -1;
        for (String frame : prefixes) {
            if (trailingStart >= 0 && trailingStart <= frame.length()) {
                String tail = frame.substring(trailingStart);
                if (!TypelessParser.hasBlockMarker(tail)) {
                    skipped++;
                    continue;
                }
            }
            List<TypelessParser.TypelessBlock> blocks = TypelessParser.parseTypelessBlocks(frame);
            if (!blocks.isEmpty() && blocks.get(blocks.size() - 1).kind == TypelessParser.BlockKind.TEXT) {
                trailingStart = blocks.get(blocks.size() - 1).sourceStart;
            } else {
                trailingStart = -1;
            }
        }
        return skipped;
    }

    private static int evalOnce(String doc) {
        List<TypelessParser.TypelessBlock> blocks = TypelessParser.parseTypelessBlocks(doc);
        int count = blocks.size();
        for (TypelessParser.TypelessBlock b : blocks) {
            if (b.kind == TypelessParser.BlockKind.TABLE) {
                JSONObject t = TypelessParser.parseMarkdownTable(b.text);
                if (t != null) count += t.length();
            } else if (b.kind == TypelessParser.BlockKind.CHECKLIST) {
                count += TypelessParser.parseChecklistItems(b.text).size();
            }
        }
        return count;
    }

    private static BenchResult summarizeBench(String name, int bytes, int iters,
                                              double[] samplesUs, long totalNs, String note) {
        Arrays.sort(samplesUs);
        double sum = 0;
        for (double v : samplesUs) sum += v;
        double mean = sum / iters;
        double p50 = percentile(samplesUs, 0.50);
        double p95 = percentile(samplesUs, 0.95);
        double p99 = percentile(samplesUs, 0.99);
        double opsPerSec = iters / (totalNs / 1_000_000_000.0);
        return new BenchResult(name, bytes, iters, opsPerSec, mean, p50, p95, p99, note);
    }

    private static double percentile(double[] sorted, double q) {
        int idx = Math.min(sorted.length - 1, Math.max(0, (int) Math.floor(q * (sorted.length - 1))));
        return sorted[idx];
    }

    // -------------------------------------------------------------------------
    // Fixtures & Assertions
    // -------------------------------------------------------------------------

    private static String buildMediumMultiCardDoc() {
        return "本次验证已完成，以下是详细结果与待办：\n"
            + "> [!TIP] 已启用 Arm KleidiAI 微内核加速，端侧推理无需联网。\n"
            + "```bash\n"
            + "adb -s 192.168.1.21:39859 shell am start -n ai.agentex.mocon.mobile/.MainActivity\n"
            + "```\n"
            + "| 模型 | Prefill | Decode | 状态 |\n"
            + "| --- | --- | --- | --- |\n"
            + "| Qwen3.5-0.8B | 213.1 tok/s | 27.4 tok/s | 推荐 |\n"
            + "| Qwen3.5-2B | 88.4 tok/s | 10.6 tok/s | 备选 |\n"
            + "- [x] 编译 llama-server-arm64-kleidiai\n"
            + "- [x] 修复工作区切换双刷问题\n"
            + "- [ ] 运行 Typeless Card 回归测试\n"
            + "如需进一步压测，请告诉我具体场景。";
    }

    private static String buildLargeReportDoc() {
        StringBuilder sb = new StringBuilder();
        String chunk = buildMediumMultiCardDoc();
        for (int i = 0; i < 20; i++) {
            if (i > 0) sb.append("\n\n");
            sb.append(chunk);
        }
        return sb.toString();
    }

    private static void assertEq(Object expected, Object actual, String label) {
        if (expected == null ? actual != null : !expected.equals(actual)) {
            throw new AssertionError(label + ": expected <" + expected + "> but got <" + actual + ">");
        }
    }

    private static void assertKind(TypelessParser.BlockKind expected, TypelessParser.BlockKind actual) {
        if (expected != actual) {
            throw new AssertionError("BlockKind: expected " + expected + " but got " + actual);
        }
    }

    private static void assertTrue(boolean cond, String label) {
        if (!cond) throw new AssertionError("Assertion failed: " + label);
    }
}
