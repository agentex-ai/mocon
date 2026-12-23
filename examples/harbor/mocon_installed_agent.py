"""Harbor BaseInstalledAgent implementation for Mocon Coding Harness.

Ready for upstream PR to `laude-institute/harbor` (`src/harbor/agents/installed/mocon.py`)
and direct use with `harbor run --agent examples.harbor.mocon_installed_agent:MoconInstalledAgent`.

Downloads the 4.0 MiB standalone Linux headless `mocon` binary from GitHub Releases
(`agentex-ai/mocon`) during container `install()`, executes `mocon --harness-run` in `run()`,
and populates Harbor's `AgentContext` (including KV cache token accounting).
"""

from __future__ import annotations

import json
import os
import shlex
from pathlib import Path
from typing import Any

from harbor.agents.installed.base import BaseInstalledAgent, with_prompt_template
from harbor.environments.base import BaseEnvironment
from harbor.models.agent.context import AgentContext

DEFAULT_RELEASE_TAG = "v0.1.0-harness"
RELEASE_BASE_URL = "https://github.com/agentex-ai/mocon/releases"


def _infer_connection(model_name: str | None) -> tuple[str | None, str | None, str | None, str | None]:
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
    if provider_l in {"openai", "azure"}:
        return "openai-responses", bare, None, "OPENAI_API_KEY"
    return "openai-chat", bare, None, "OPENAI_API_KEY"


class MoconInstalledAgent(BaseInstalledAgent):
    """Installed Harbor agent for Mocon Coding Harness (4.0 MiB Rust headless binary)."""

    CONTAINER_BIN = "/usr/local/bin/mocon"
    PROMPT_FILE = "/tmp/mocon-prompt.txt"
    TRAJECTORY_FILE = "/tmp/mocon-trajectory.json"

    def __init__(
        self,
        logs_dir: Path,
        model_name: str | None = None,
        version: str | None = None,
        provider_url: str | None = None,
        protocol: str | None = None,
        api_key_env: str | None = None,
        plan_model: str | None = None,
        reasoning_effort: str | None = None,
        no_critic: bool = False,
        max_rounds: int = 96,
        max_tools: int = 240,
        timeout_secs: int | None = None,
        **kwargs: Any,
    ) -> None:
        super().__init__(logs_dir=logs_dir, model_name=model_name, version=version, **kwargs)
        self.provider_url = provider_url
        self.protocol = protocol
        self.api_key_env = api_key_env
        self.plan_model = plan_model
        self.reasoning_effort = reasoning_effort
        self.no_critic = str(no_critic).lower() in {"1", "true", "yes"} if isinstance(no_critic, str) else bool(no_critic)
        self.max_rounds = int(max_rounds)
        self.max_tools = int(max_tools)
        self.timeout_secs = int(timeout_secs) if timeout_secs is not None else None

    @staticmethod
    def name() -> str:
        return "mocon"

    async def install(self, environment: BaseEnvironment) -> None:
        tag = self._version or DEFAULT_RELEASE_TAG
        url_prefix = (
            f"{RELEASE_BASE_URL}/download/{tag}"
            if tag != "latest"
            else f"{RELEASE_BASE_URL}/latest/download"
        )
        install_cmd = (
            "set -euo pipefail\n"
            "if [ -x /usr/local/bin/mocon ]; then exit 0; fi\n"
            'ARCH="$(uname -m)"\n'
            'case "$ARCH" in\n'
            '  x86_64|amd64) ASSET="mocon-linux-x86_64" ;;\n'
            '  aarch64|arm64) ASSET="mocon-linux-aarch64" ;;\n'
            '  *) echo "Unsupported arch: $ARCH" >&2; exit 1 ;;\n'
            "esac\n"
            f'curl -fsSL "{url_prefix}/${{ASSET}}" -o /usr/local/bin/mocon\n'
            "chmod +x /usr/local/bin/mocon\n"
        )
        await self.exec_as_root(environment, command=install_cmd)

    @with_prompt_template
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
        if self.timeout_secs and self.timeout_secs > 0:
            cmd_parts.extend(["--timeout-secs", str(self.timeout_secs)])

        local_prompt = self.logs_dir / "mocon-prompt.txt"
        self.logs_dir.mkdir(parents=True, exist_ok=True)
        local_prompt.write_text(instruction, encoding="utf-8")
        await environment.upload_file(local_prompt, self.PROMPT_FILE)

        await self.exec_as_agent(environment, command=" ".join(cmd_parts), env=env)

        local_trajectory = self.logs_dir / "mocon-trajectory.json"
        try:
            await environment.download_file(self.TRAJECTORY_FILE, local_trajectory)
        except Exception:
            return
        self.populate_context_post_run(context)

    def populate_context_post_run(self, context: AgentContext) -> None:
        local_trajectory = self.logs_dir / "mocon-trajectory.json"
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
            "rounds": data.get("rounds"),
            "tool_calls": data.get("tool_calls"),
            "compactions": data.get("compactions"),
            "critic_verdict": data.get("critic_verdict"),
            "critic_revisions": data.get("critic_revisions"),
            "total_tokens": data.get("total_tokens"),
            "elapsed_ms": data.get("elapsed_ms"),
        }
