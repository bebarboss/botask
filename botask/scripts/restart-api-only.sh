#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.bun/bin:$PATH"
cd "$HOME/botask"
sed -i 's/\r$//' .env
sudo service docker start || true
sleep 2
# Start docker services + server without relying on vite staying in this shell.
# Use start.sh but then we only need API; app on Windows covers 3010.
nohup bash scripts/start.sh > botask/start.nohup.log 2>&1 &
echo "pid $!"
for i in $(seq 1 90); do
  code=$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:3001/health || true)
  if [ "$code" = "200" ]; then
    echo API_UP
    curl -s http://127.0.0.1:3001/health || true
    exit 0
  fi
  sleep 2
done
echo API_TIMEOUT
tail -50 botask/start.nohup.log || true
exit 1
