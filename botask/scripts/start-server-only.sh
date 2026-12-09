#!/usr/bin/env bash
set -euo pipefail
cd /home/botask/botask
export OPENBOT_BACKEND_TAG=main
set -a
while IFS= read -r line; do
  case "$line" in ''|\#*) continue ;; *=*) export "$line" ;; esac
done < <(sed 's/\r$//' backend-images.env)
set +a
# Windows Vite owns 3010; leave SERVER_APP_PORT empty so compose does not bind it.
export SERVER_APP_PORT=
# Ensure ollama container URL stays on proxy
grep OPENAI_CONTAINER_BASE_URL .env || true

docker compose up -d postgres object-storage
docker compose up -d --force-recreate --no-deps server
for i in $(seq 1 40); do
  if curl -sS -m 2 http://127.0.0.1:3001/health 2>/dev/null | grep -q ok; then
    echo SERVER_OK
    curl -sS http://127.0.0.1:3001/health
    exit 0
  fi
  sleep 2
done
echo SERVER_FAIL
docker compose ps
docker compose logs --tail=30 server || true
exit 1
