#!/usr/bin/env bash
set -euo pipefail
cd /home/botask/botask
pkill -f ollama-docker-proxy.py || true
sleep 1
cp /mnt/c/Users/blueb/Documents/botask/botask/scripts/ollama-docker-proxy.py /tmp/ollama-docker-proxy.py
sed -i 's/\r$//' /tmp/ollama-docker-proxy.py
nohup python3 /tmp/ollama-docker-proxy.py >/tmp/ollama-docker-proxy.log 2>&1 &
echo "proxy $!"
sleep 1
cat /tmp/ollama-docker-proxy.log || true

sed -i 's|^OPENAI_CONTAINER_BASE_URL=.*|OPENAI_CONTAINER_BASE_URL=http://172.18.0.1:11435/v1|' .env
grep -E '^(OPENAI_BASE_URL|OPENAI_CONTAINER_BASE_URL)=' .env

echo "=== probe from WSL host ==="
curl -sS -m 3 -o /dev/null -w "host:%{http_code}\n" http://172.18.0.1:11435/api/tags || true
echo "=== probe from server container ==="
docker compose exec -T server sh -c 'curl -sS -m 5 -o /dev/null -w "%{http_code}\n" http://172.18.0.1:11435/api/tags'

# Restart server with new env
export OPENBOT_BACKEND_TAG=main
set -a
while IFS= read -r line; do
  case "$line" in ''|\#*) continue ;; *=*) export "$line" ;; esac
done < <(sed 's/\r$//' backend-images.env)
set +a
# Ensure compose passes OPENAI_CONTAINER_BASE_URL - start.sh style
docker compose up -d --force-recreate server
sleep 8
curl -sS -m 5 http://127.0.0.1:3001/health || true
echo
echo FIXED_OLLAMA_ROUTE
