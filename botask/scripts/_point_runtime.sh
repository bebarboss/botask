#!/usr/bin/env bash
set -euo pipefail
# Ensure WSL .env matches E workspace for Ollama docker route
SRC="/mnt/e/botask V2"
DST=/home/botask/botask
cp "$SRC/.env" "$DST/.env"
sed -i 's/\r$//' "$DST/.env"
sed -i 's|^OPENAI_CONTAINER_BASE_URL=.*|OPENAI_CONTAINER_BASE_URL=http://172.18.0.1:11435/v1|' "$DST/.env"
# also keep E in sync
sed -i 's|^OPENAI_CONTAINER_BASE_URL=.*|OPENAI_CONTAINER_BASE_URL=http://172.18.0.1:11435/v1|' "$SRC/.env" || true
grep -E '^(OPENAI_BASE_URL|OPENAI_CONTAINER_BASE_URL)=' "$DST/.env"

# proxy
if ! pgrep -f ollama-docker-proxy >/dev/null; then
  setsid python3 /home/botask/ollama-docker-proxy.py >/home/botask/ollama-docker-proxy.log 2>&1 &
  sleep 1
fi
pgrep -af ollama-docker-proxy || true
ss -ltn | grep 11435 || true

cd "$DST"
export SERVER_APP_PORT=
set -a
# shellcheck disable=SC1091
[ -f backend-images.env ] && . ./backend-images.env
set +a
docker compose up -d --force-recreate --no-deps server
sleep 5
docker exec botask-server-1 printenv OPENAI_BASE_URL
curl -sS -m 3 -o /dev/null -w "health:%{http_code}\n" http://127.0.0.1:3001/health || true
