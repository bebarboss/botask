#!/usr/bin/env bash
set -euo pipefail
cd /home/botask/botask
# stop previous
pkill -f ollama-docker-proxy.py || true
sleep 1
# copy script into linux fs for reliability
cp /mnt/c/Users/blueb/Documents/botask/botask/scripts/ollama-docker-proxy.py /tmp/ollama-docker-proxy.py
sed -i 's/\r$//' /tmp/ollama-docker-proxy.py
nohup python3 /tmp/ollama-docker-proxy.py >/tmp/ollama-docker-proxy.log 2>&1 &
echo "proxy pid $!"
sleep 1
cd /home/botask/botask
echo "=== test from server ==="
docker compose exec -T server sh -c 'curl -sS -m 5 -o /dev/null -w "%{http_code}\n" http://host.docker.internal:11434/api/tags'
docker compose exec -T server sh -c 'curl -sS -m 5 http://host.docker.internal:11434/api/tags' | head -c 160
echo
echo PROXY_OK
