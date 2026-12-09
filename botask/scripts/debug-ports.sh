#!/bin/bash
set -euo pipefail
cd "$HOME/botask"
echo "=== port-related env ==="
grep -E '^(APP_PORT|SERVER_PORT|COMPUTER_PORT|LANGGRAPH|SUPERVISOR|POSTGRES|HOST)=' .env || true
echo "=== od -c first ports ==="
grep -nE 'PORT=' .env | head -20 | while read -r L; do echo "$L" | od -c | head -2; done
echo "=== pull.log ==="
tail -40 .logs/pull.log 2>/dev/null || true
echo "=== try compose config ports ==="
export PATH="$HOME/.bun/bin:$PATH"
# show how compose sees SERVER_PORT
set -a; source <(grep -E '^(SERVER_PORT|APP_PORT|COMPUTER_PORT)=' .env | sed 's/\r$//'); set +a
echo "SERVER_PORT=[$SERVER_PORT]"
docker compose config 2>&1 | head -5
docker compose config 2>&1 | grep -n '3001\|published\|host_port\|SERVER' | head -40
