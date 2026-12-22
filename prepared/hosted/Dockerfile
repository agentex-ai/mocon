FROM python:3.12-slim-trixie

RUN apt-get update && apt-get install -y --no-install-recommends curl libgomp1 ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && pip install --no-cache-dir mcp-server-time==2026.11.27

RUN curl -fsSL --retry 3 https://github.com/ggml-org/llama.cpp/releases/download/b12774/llama-b12774-bin-ubuntu-x64.tar.gz -o /tmp/llama.tar.gz \
    && echo 'ab5837cca2317cfb7ecb5f85b550934e7355cd9df74cdde6e106581457034dbb  /tmp/llama.tar.gz' | sha256sum -c \
    && tar -xzf /tmp/llama.tar.gz -C /opt \
    && rm /tmp/llama.tar.gz

RUN curl -fsSL --retry 3 https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/f6d5376be1edb4d416d56da11e5397a961aca8ae/Qwen3.5-2B-Q4_K_M.gguf -o /opt/author.gguf \
    && echo 'aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223  /opt/author.gguf' | sha256sum -c \
    && useradd -m -u 1000 mocon

ENV LD_LIBRARY_PATH=/opt/llama-b12774
WORKDIR /app
COPY prepare.py run.py skill-wrap.py date_mcp.py start.sh ./
USER mocon
EXPOSE 7860
CMD ["/bin/sh", "/app/start.sh"]
