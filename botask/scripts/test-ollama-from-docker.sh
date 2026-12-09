#!/bin/bash
set -euo pipefail
cd /home/botask/botask
echo "=== env model urls ==="
grep -E '^(OPENAI_BASE_URL|OPENAI_CONTAINER_BASE_URL)=' .env
echo "=== from server container ==="
docker compose exec -T server sh -c 'wget -qO- http://host.docker.internal:11434/api/tags | head -c 200 || curl -s http://host.docker.internal:11434/api/tags | head -c 200 || echo FAIL'
echo
echo "=== gateway IP ==="
ip route | awk '/default/ {print $3}'
