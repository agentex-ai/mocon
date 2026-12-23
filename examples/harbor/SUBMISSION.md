# Submitting Mocon Coding Harness to Harbor & `harness-hub/harness-leaderboard`

## Release Artifacts
- **Repository**: `https://github.com/agentex-ai/mocon`
- **Release Tag**: `v0.1.0-harness`
- **Standalone Linux Binaries** (4.0 MiB, zero runtime dependencies, embedded `webpki-roots` TLS):
  - `https://github.com/agentex-ai/mocon/releases/download/v0.1.0-harness/mocon-linux-x86_64`
  - `https://github.com/agentex-ai/mocon/releases/download/v0.1.0-harness/mocon-linux-aarch64`

---

## Step 1: Upstream PR to `laude-institute/harbor`
1. Copy `examples/harbor/mocon_installed_agent.py` to `src/harbor/agents/installed/mocon.py` (and register `MOCON = "mocon"` in `AgentName`).
2. Verify end-to-end with Harbor CLI:
   ```bash
   harbor run -d terminal-bench@2.0 -l 3 -n 3 \
     --agent examples.harbor.mocon_installed_agent:MoconInstalledAgent \
     -m anthropic/claude-sonnet-4-6
   ```

---

## Step 2: Community Submission to `harness-hub/harness-leaderboard`
Open a new Discussion at `https://huggingface.co/spaces/harness-hub/harness-leaderboard/discussions`:

**Title**: `[Harness Submission] Mocon Coding Harness v0.1.0-harness`

**Body**:
```markdown
### Harness Summary
- **Name**: `mocon` (Mocon Coding Harness)
- **Version**: `v0.1.0-harness`
- **Repository**: https://github.com/agentex-ai/mocon
- **Release Binaries**: https://github.com/agentex-ai/mocon/releases/tag/v0.1.0-harness (`mocon-linux-x86_64`, `mocon-linux-aarch64`, 4.0 MiB standalone Rust binary)
- **Harbor Adapter**: `examples/harbor/mocon_installed_agent.py` (`BaseInstalledAgent`)

### Architecture Highlights
- **Zero-dependency 4.0 MiB Rust binary** with embedded `webpki-roots` TLS (works inside bare containers without `ca-certificates` or Node/Python runtimes).
- **Minimal 6-tool coding surface**: `exec_shell` (with parallel `commands` batching, orphan-daemon Pipe Guard, timeout partial-output capture, and non-interactive child defaults), `read_file`, `edit_file` (atomic multi-hunk `edits`, CRLF & trailing-whitespace fallback, ±2-line numbered confirmation snippet), `write_file`, `search_files` (`rg` fast-path + wildcard filter), `list_dir`.
- **Prompt Caching & Context Management**: Anthropic `cache_control` ephemeral breakpoints + OpenAI Responses `prompt_cache_key`, tool output spillover-to-file (`read_file` readable), and semantic trajectory compaction (~98% KV cache hit rate on Terminal-Bench).
- **Reliability & Quality**: Independent Pre-Completion Verification Critic (isolated single-turn JSON audit), optional Reasoning Sandwich (`--plan-model` / `--reasoning-effort`), stagnation & shell no-progress breakers, `finish_reason=length` graceful recovery, and `--timeout-secs` soft wall-clock budget.

### Reproducible Smoke Test (Harbor 0.31.0)
```bash
PYTHONPATH=. harbor run -d terminal-bench@2.0 -l 5 -n 5 \
  --agent examples.harbor.mocon_installed_agent:MoconInstalledAgent \
  -m deepseek/deepseek-chat
```
```
