#!/bin/sh
set -eu
: "${MOCON_SKILL_BUILD_TOKEN:?Configure the Skill build token}"

state=$(mktemp -d)
cat >"$state/tools.json" <<'JSON'
{
  "mcpServers": {
    "time": {"command": "/usr/local/bin/python", "args": ["-m", "mcp_server_time", "--local-timezone", "UTC"]},
    "date": {"command": "/usr/local/bin/python", "args": ["/app/date_mcp.py", "--date", "/usr/bin/date"]}
  }
}
JSON

# ponytail: one model slot and a fixed public tool inventory on the free CPU worker.
/opt/llama-b12774/llama-server -m /opt/author.gguf --alias qwen3.5-2b --host 127.0.0.1 --port 8080 \
    --jinja --reasoning off -c 12288 -np 1 -t 2 --no-webui &
model_pid=$!
python -X utf8 prepare.py scan --client-config "$state/tools.json" --server time --server date --output "$state/inventory"
for attempt in $(seq 1 60); do
    if curl -fs --max-time 1 http://127.0.0.1:8080/health >/dev/null; then
        exec python -X utf8 prepare.py serve-skills --public-worker --port 7860 \
            --inventory "$state/inventory" --output "$state/builds" \
            --draft-model qwen3.5-2b --draft-timeout 55 --build-token-env MOCON_SKILL_BUILD_TOKEN
    fi
    kill -0 "$model_pid"
    sleep 1
done
echo 'Skill author model failed to become ready.' >&2
exit 1
