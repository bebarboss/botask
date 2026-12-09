#!/bin/bash
set -euo pipefail
export PATH="$HOME/.bun/bin:$PATH"
cd "$HOME/botask"
sudo service docker start
sleep 2
# ensure LF env
sed -i 's/\r$//' .env
nohup bash scripts/start.sh > botask/start.nohup.log 2>&1 &
echo "start pid $!"
for i in $(seq 1 90); do
  code=$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:3010 || true)
  if [ "$code" = "200" ]; then
    echo APP_UP_AFTER_MIRROR
    exit 0
  fi
  sleep 2
done
echo APP_TIMEOUT
tail -40 botask/start.nohup.log || true
exit 1
