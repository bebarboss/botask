#!/usr/bin/env bash
set -euo pipefail
echo "=== ss ==="
ss -ltnp | grep 11434 || true
ss -ltn | grep 11434 || true
echo "=== fuser ==="
for ip in 172.17.0.1 172.18.0.1 172.19.0.1 172.20.0.1 0.0.0.0 127.0.0.1; do
  echo -n "$ip: "
  (echo >/dev/tcp/$ip/11434) >/dev/null 2>&1 && echo open || echo closed
done
echo "=== curl local interfaces ==="
for ip in 127.0.0.1 172.17.0.1 172.18.0.1 172.19.0.1 172.20.0.1; do
  code=$(curl -sS -m 2 -o /dev/null -w '%{http_code}' http://$ip:11434/api/tags || echo fail)
  echo "$ip -> $code"
done
