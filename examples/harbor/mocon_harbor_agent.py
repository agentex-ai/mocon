"""Harbor BaseAgent adapter for Mocon Coding Harness (`mocon --harness-run`).

Uploads a local Linux headless `mocon` binary directly into each Harbor task container
during `setup()`, executes `mocon --harness-run` in `run()`, downloads `mocon-trajectory.json`
back to `self.logs_dir`, and populates Harbor's `AgentContext` (including cached tokens).

Usage with Harbor CLI:
    export MOCON_BINARY=/root/mocon-linux-out/mocon
    export DEEPSEEK_API_KEY=...    # or ANTHROPIC_API_KEY / OPENAI_API_KEY
    PYTHONPATH=. harbor run -d terminal-bench@2.0 -n 3 \
        --agent-import-path examples.harbor.mocon_harbor_agent:MoconHarborAgent \
        -m deepseek/deepseek-chat
"""

from __future__ import annotations

import json
import os
import shlex
from pathlib import Path
from typing import Any

try:
    from harbor.agents.base import BaseAgent
    from harbor.environments.base import BaseEnvironment
    from harbor.models.agent.context import AgentContext
except ImportError:  # pragma: no cover - allows offline import/testing without harbor installed

    class BaseEnvironment:  # type: ignore[no-redef]
        async def upload_file(self, source_path: Path | str, target_path: str) -> None: ...
        async def download_file(self, source_path: str, target_path: Path | str) -> None: ...
        async def exec(self, command: str, env: dict[str, str] | None = None) -> Any: ...

    class AgentContext:  # type: ignore[no-redef]
        def __init__(self) -> None:
            self.n_input_tokens: int | None = None
            self.n_cache_tokens: int | None = None
            self.n_output_tokens: int | None = None
            self.metadata: dict[str, Any] | None = None

    class BaseAgent:  # type: ignore[no-redef]
        def __init__(self, logs_dir: Path, model_name: str | None = None, **kwargs: Any):
            self.logs_dir = logs_dir
            self.model_name = model_name
            self.extra_kwargs = kwargs


def _infer_connection(model_name: str | None) -> tuple[str | None, str | None, str | None, str | None]:
    """Maps Harbor 'provider/model' strings into (protocol, bare_model, default_base_url, default_key_env)."""
    if not model_name:
        return None, None, None, None
    raw = model_name.strip()
    if "/" not in raw:
        if raw.startswith("claude"):
            return "anthropic-messages", raw, None, "ANTHROPIC_API_KEY"
        if raw.startswith("deepseek"):
            return "openai-chat", raw, "https://api.deepseek.com/v1", "DEEPSEEK_API_KEY"
        return "openai-chat", raw, None, "OPENAI_API_KEY"

    provider, bare = raw.split("/", 1)
    provider_l = provider.lower()
    if provider_l in {"anthropic", "claude"}:
        return "anthropic-messages", bare, None, "ANTHROPIC_API_KEY"
    if provider_l == "deepseek":
        return "openai-chat", bare, "https://api.deepseek.com/v1", "DEEPSEEK_API_KEY"
    if provider_l in {"google", "gemini"}:
        return "gemini", bare, None, "GEMINI_API_KEY"
    return "openai-chat", bare, None, "OPENAI_API_KEY"


class MoconHarborAgent(BaseAgent):
    """Runs headless `mocon --harness-run` inside Harbor evaluation containers.

    Configuration is passed via Harbor `--agent-kwarg key=value` instead of custom env vars.
    Only standard provider API keys (e.g. DEEPSEEK_API_KEY / ANTHROPIC_API_KEY / OPENAI_API_KEY)
    are forwarded through the container environment.
    """

    TRAJECTORY_FILE = "/tmp/mocon-trajectory.json"
    PROMPT_FILE = "/tmp/mocon-prompt.txt"
    CONTAINER_BIN = "/usr/local/bin/mocon"

    def __init__(
        self,
        logs_dir: Path,
        model_name: str | None = None,
        binary: str | None = None,
        provider_url: str | None = None,
        protocol: str | None = None,
        api_key_env: str | None = None,
        plan_model: str | None = None,
        reasoning_effort: str | None = None,
        no_critic: bool = False,
        tier: str | None = None,
        advisor_cmd: str | None = None,
        advisor_url: str | None = None,
        verify_cmd: str | None = None,
        max_rounds: int = 96,
        max_tools: int = 240,
        timeout_secs: int | None = None,
        **kwargs: Any,
    ) -> None:
        super().__init__(logs_dir=logs_dir, model_name=model_name, **kwargs)
        self.binary = binary
        self.provider_url = provider_url
        self.protocol = protocol
        self.api_key_env = api_key_env
        self.plan_model = plan_model
        self.reasoning_effort = reasoning_effort
        self.no_critic = str(no_critic).lower() in {"1", "true", "yes"} if isinstance(no_critic, str) else bool(no_critic)
        self.tier = tier
        self.advisor_cmd = advisor_cmd
        self.advisor_url = advisor_url
        self.verify_cmd = verify_cmd
        self.max_rounds = int(max_rounds)
        self.max_tools = int(max_tools)
        self.timeout_secs = int(timeout_secs) if timeout_secs is not None else None

    @staticmethod
    def name() -> str:
        return "mocon-harness"

    def version(self) -> str | None:
        return "0.1.0"

    async def setup(self, environment: BaseEnvironment) -> None:
        binary = Path(
            self.binary
            or os.environ.get("MOCON_BINARY")
            or "/root/mocon-linux-out/mocon"
        )
        if not binary.is_file():
            raise FileNotFoundError(
                f"Linux headless mocon binary not found at {binary}. "
                "Build it with `cargo build --locked --release --no-default-features -p mocon` "
                "and pass `--agent-kwarg binary=/path/to/mocon`."
            )
        await environment.upload_file(binary, self.CONTAINER_BIN)
        await environment.exec(f"chmod +x {shlex.quote(self.CONTAINER_BIN)}")

    async def run(
        self,
        instruction: str,
        environment: BaseEnvironment,
        context: AgentContext,
    ) -> None:
        inferred_protocol, bare_model, default_base_url, default_key_env = _infer_connection(
            self.model_name
        )
        protocol = self.protocol or inferred_protocol
        provider_url = self.provider_url or default_base_url
        api_key_env = self.api_key_env or default_key_env

        # Forward only required secret/provider env vars into the container.
        env: dict[str, str] = {}
        if api_key_env and (secret := os.environ.get(api_key_env)):
            env[api_key_env] = secret
        for base_url_key in ("ANTHROPIC_BASE_URL", "OPENAI_BASE_URL"):
            if not provider_url and (val := os.environ.get(base_url_key)):
                env[base_url_key] = val

        cmd_parts = [
            shlex.quote(self.CONTAINER_BIN),
            "--harness-run",
            "--prompt-file",
            shlex.quote(self.PROMPT_FILE),
            "--workspace",
            ".",
            "--max-rounds",
            str(self.max_rounds),
            "--max-tools",
            str(self.max_tools),
            "--trajectory",
            shlex.quote(self.TRAJECTORY_FILE),
        ]
        if bare_model:
            cmd_parts.extend(["--model", shlex.quote(bare_model)])
        if self.plan_model:
            cmd_parts.extend(["--plan-model", shlex.quote(self.plan_model)])
        if self.reasoning_effort:
            cmd_parts.extend(["--reasoning-effort", shlex.quote(self.reasoning_effort)])
        if self.no_critic:
            cmd_parts.append("--no-critic")
        if protocol:
            cmd_parts.extend(["--protocol", shlex.quote(protocol)])
        if provider_url:
            cmd_parts.extend(["--provider-url", shlex.quote(provider_url)])
        if api_key_env and api_key_env in env:
            cmd_parts.extend(["--api-key-env", shlex.quote(api_key_env)])
        if self.tier:
            cmd_parts.extend(["--tier", shlex.quote(self.tier)])
        if self.advisor_cmd:
            cmd_parts.extend(["--advisor-cmd", shlex.quote(self.advisor_cmd)])
        if self.advisor_url:
            cmd_parts.extend(["--advisor-url", shlex.quote(self.advisor_url)])
        if self.verify_cmd:
            cmd_parts.extend(["--verify-cmd", shlex.quote(self.verify_cmd)])
        if self.timeout_secs and self.timeout_secs > 0:
            cmd_parts.extend(["--timeout-secs", str(self.timeout_secs)])

        # Upload instruction safely to avoid shell-escaping or heredoc-delimiter collisions.
        local_prompt = self.logs_dir / "mocon-prompt.txt"
        self.logs_dir.mkdir(parents=True, exist_ok=True)
        local_prompt.write_text(instruction, encoding="utf-8")
        await environment.upload_file(local_prompt, self.PROMPT_FILE)

        exec_result = await environment.exec(" ".join(cmd_parts), env=env)
        (self.logs_dir / "mocon-stdout.log").write_text(
            (getattr(exec_result, "stdout", None) or "")
            + "\n"
            + (getattr(exec_result, "stderr", None) or ""),
            encoding="utf-8",
        )

        local_trajectory = self.logs_dir / "mocon-trajectory.json"
        try:
            await environment.download_file(self.TRAJECTORY_FILE, local_trajectory)
        except Exception:
            return

        if not local_trajectory.is_file():
            return
        try:
            data = json.loads(local_trajectory.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            return

        context.n_input_tokens = int(data.get("input_tokens", 0))
        context.n_cache_tokens = int(data.get("cached_input_tokens", 0))
        context.n_output_tokens = int(data.get("output_tokens", 0))
        context.metadata = {
            "status": data.get("status"),
            "model": data.get("model"),
            "plan_model": data.get("plan_model"),
            "reasoning_effort": data.get("reasoning_effort"),
            "initial_tier": data.get("initial_tier"),
            "effective_tier": data.get("effective_tier"),
            "tier_downgraded": data.get("tier_downgraded"),
            "rounds": data.get("rounds"),
            "tool_calls": data.get("tool_calls"),
            "compactions": data.get("compactions"),
            "verification_passed": data.get("verification_passed"),
            "critic_verdict": data.get("critic_verdict"),
            "critic_revisions": data.get("critic_revisions"),
            "total_tokens": data.get("total_tokens"),
            "elapsed_ms": data.get("elapsed_ms"),
        }
