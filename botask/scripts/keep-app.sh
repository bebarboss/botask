#!/bin/bash
set -euo pipefail
export PATH="$HOME/.bun/bin:$PATH"
cd "$HOME/botask"
# If not listening, start via start.sh under nohup so SIGHUP won't kill vite
if ! ss -ltn | grep -q ':3010'; then
  nohup bash scripts/start.sh > botask/start.nohup.log 2>&1 &
  echo "started pid $!"
  for i in $(seq 1 60); do
    if curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:3010 | grep -q 200; then
      echo APP_UP
      exit 0
    fi
    sleep 2
  done
  echo APP_TIMEOUT
  exit 1
fi
echo APP_ALREADY_UP
curl -s -o /dev/null -w 'app:%{http_code}\n' http://127.0.0.1:3010
