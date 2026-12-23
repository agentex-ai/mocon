"""Harbor BaseInstalledAgent adapter for Mocon Coding Harness (`mocon --harness-run`).

Usage with Harbor CLI:
    export MOCON_BINARY=/path/to/linux-x86_64/mocon
    export ANTHROPIC_API_KEY=...   # or OPENAI_API_KEY / OPENAI_BASE_URL
    harbor run -d terminal-bench@2.0 \
        --agent-import-path examples.harbor.mocon_harbor_agent:MoconHarborAgent \
        -m anthropic/claude-sonnet-4-6
"""

from __future__ import annotations

import json
import os
import shlex
from pathlib import Path
from typing import Any

try:
    from harbor.agents.installed.base import BaseInstalledAgent, ExecInput
    from harbor.models.agent.context import AgentContext
except ImportError:  # pragma: no cover - allows offline import/testing without harbor installed

    class ExecInput:  # type: ignore[no-redef]
        def __init__(self, command: str, env: dict[str, str] | None = None):
            self.command = command
            self.env = env or {}

    class AgentContext:  # type: ignore[no-redef]
        def __init__(self) -> None:
            self.n_input_tokens: int | None = None
            self.n_output_tokens: int | None = None
            self.metadata: dict[str, Any] = {}

    class BaseInstalledAgent:  # type: ignore[no-redef]
        def __init__(self, logs_dir: Path, model_name: str | None = None, **kwargs: Any):
            self.logs_dir = logs_dir
            self.model_name = model_name
            self.extra_kwargs = kwargs


def _infer_protocol_and_model(model_name: str | None) -> tuple[str | None, str | None]:
    """Splits Harbor 'provider/model' strings into (mocon_protocol, bare_model)."""
    if not model_name:
        return None, None
    raw = model_name.strip()
    if "/" not in raw:
        if raw.startswith("claude"):
            return "anthropic-messages", raw
        return "openai-chat", raw
    provider, bare = raw.split("/", 1)
    provider_l = provider.lower()
    if provider_l in {"anthropic", "claude"}:
        return "anthropic-messages", bare
    if provider_l in {"google", "gemini"}:
        return "gemini", bare
    return "openai-chat", bare


class MoconHarborAgent(BaseInstalledAgent):
    """Runs headless `mocon --harness-run` inside Harbor evaluation containers."""

    TRAJECTORY_FILE = "/tmp/mocon-trajectory.json"
    PROMPT_FILE = "/tmp/mocon-prompt.txt"
    CONTAINER_BIN = "/usr/local/bin/mocon"

    @staticmethod
    def name() -> str:
        return "mocon-harness"

    def version(self) -> str | None:
        return "0.1.0"

    @property
    def _install_agent_template_path(self) -> Path:
        return Path(__file__).parent / "install-mocon.sh.j2"

    def create_run_agent_commands(self, instruction: str) -> list[ExecInput]:
        protocol, bare_model = _infer_protocol_and_model(self.model_name)
        env: dict[str, str] = {
            "MOCON_HARNESS_PROFILE": "coding",
        }
        for key in (
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_BASE_URL",
            "OPENAI_API_KEY",
            "OPENAI_BASE_URL",
            "GEMINI_API_KEY",
            "MOCON_HARNESS_BASE_URL",
            "MOCON_HARNESS_PROTOCOL",
            "MOCON_HARNESS_API_KEY_ENV",
            "MOCON_HARNESS_VERIFY_CMD",
        ):
            if val := os.environ.get(key):
                env[key] = val

        max_rounds = int(os.environ.get("MOCON_MAX_ROUNDS", "64"))
        max_tools = int(os.environ.get("MOCON_MAX_TOOLS", "160"))

        cmd_parts = [
            shlex.quote(self.CONTAINER_BIN),
            "--harness-run",
            "--prompt-file",
            shlex.quote(self.PROMPT_FILE),
            "--workspace",
            ".",
            "--max-rounds",
            str(max_rounds),
            "--max-tools",
            str(max_tools),
            "--trajectory",
            shlex.quote(self.TRAJECTORY_FILE),
        ]
        if bare_model:
            cmd_parts.extend(["--model", shlex.quote(bare_model)])
        if protocol:
            cmd_parts.extend(["--protocol", shlex.quote(protocol)])

        write_prompt = (
            f"cat <<'__MOCON_EOF__' > {shlex.quote(self.PROMPT_FILE)}\n"
            f"{instruction}\n"
            "__MOCON_EOF__"
        )
        run_cmd = " ".join(cmd_parts)
        return [
            ExecInput(command=f"{write_prompt}\n{run_cmd}", env=env),
        ]

    def populate_context_post_run(self, context: AgentContext) -> None:
        local_trajectory = self.logs_dir / "mocon-trajectory.json"
        if not local_trajectory.is_file():
            return
        try:
            data = json.loads(local_trajectory.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            return

        context.n_input_tokens = int(data.get("input_tokens", 0))
        context.n_output_tokens = int(data.get("output_tokens", 0))
        context.metadata = {
            "status": data.get("status"),
            "model": data.get("model"),
            "rounds": data.get("rounds"),
            "tool_calls": data.get("tool_calls"),
            "compactions": data.get("compactions"),
            "verification_passed": data.get("verification_passed"),
            "total_tokens": data.get("total_tokens"),
            "elapsed_ms": data.get("elapsed_ms"),
        }
