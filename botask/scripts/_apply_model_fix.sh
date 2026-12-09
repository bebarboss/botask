#!/usr/bin/env bash
set -euo pipefail
SRC="/mnt/e/botask V2"
DST=/home/botask/botask
cp "$SRC/.env" "$DST/.env"
cp "$SRC/examples/personal/model.yaml" "$DST/examples/personal/model.yaml"
sed -i 's/\r$//' "$DST/.env" "$DST/examples/personal/model.yaml"
mkdir -p "$DST/.openbot" "$DST/.logs"
grep -E '^(BOT_MODEL|OPENAI_BASE_URL|OPENAI_CONTAINER_BASE_URL)=' "$DST/.env"
cat "$DST/examples/personal/model.yaml"
cd "$DST"
export SERVER_APP_PORT=
set -a
# shellcheck disable=SC1091
[ -f backend-images.env ] && . ./backend-images.env
set +a
docker compose up -d --force-recreate --no-deps server
sleep 6
docker exec botask-server-1 printenv BOT_MODEL OPENAI_BASE_URL || true
curl -sS -m 5 -o /dev/null -w "health:%{http_code}\n" http://127.0.0.1:3001/health || true
