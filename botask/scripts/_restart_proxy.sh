#!/usr/bin/env bash
set -euo pipefail
SRC=/mnt/c/Users/blueb/Documents/botask/botask/scripts/ollama-docker-proxy.py
cp "$SRC" /tmp/ollama-docker-proxy.py
sed -i 's/\r$//' /tmp/ollama-docker-proxy.py
pkill -f ollama-docker-proxy.py || true
sleep 1
nohup python3 /tmp/ollama-docker-proxy.py >/tmp/ollama-docker-proxy.log 2>&1 &
sleep 1
cat /tmp/ollama-docker-proxy.log
ss -ltn | grep 11435 || true
python3 -c "import urllib.request; print(urllib.request.urlopen('http://172.18.0.1:11435/api/tags', timeout=5).status)"
