#!/usr/bin/env bash
# Sync editable source from Windows workspace e:\botask V2 into WSL runtime ~/botask.
set -euo pipefail
SRC="/mnt/e/botask V2"
DST="/home/botask/botask"
if [[ ! -f "$SRC/package.json" ]]; then
  echo "missing $SRC/package.json" >&2
  exit 1
fi
rsync -a --delete \
  --exclude node_modules \
  --exclude .git \
  --exclude 'node_modules._partial_delete_later' \
  --exclude '.logs' \
  --exclude 'botask/win-dev.*.log' \
  "$SRC/" "$DST/"
# Keep LF on .env for compose
sed -i 's/\r$//' "$DST/.env" 2>/dev/null || true
echo "synced $SRC -> $DST"
grep -E '^(OPENAI_BASE_URL|OPENAI_CONTAINER_BASE_URL)=' "$DST/.env" || true
