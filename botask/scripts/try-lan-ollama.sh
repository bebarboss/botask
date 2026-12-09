#!/bin/bash
set -euo pipefail
cd /home/botask/botask
WIN_IP=192.168.1.109
echo "try $WIN_IP from container"
docker compose exec -T server sh -c "curl -sS -m 5 -o /dev/null -w '%{http_code}\n' http://$WIN_IP:11434/api/tags || echo fail"
# Update env if works
if docker compose exec -T server sh -c "curl -sS -m 5 -o /dev/null -w '%{http_code}' http://$WIN_IP:11434/api/tags" | grep -q 200; then
  sed -i "s|^OPENAI_CONTAINER_BASE_URL=.*|OPENAI_CONTAINER_BASE_URL=http://$WIN_IP:11434/v1|" .env
  # server may also use OPENAI_BASE_URL when in container - set both container-facing
  grep -E '^(OPENAI_BASE_URL|OPENAI_CONTAINER_BASE_URL)=' .env
  echo NEED_RESTART_SERVER
else
  echo LAN_IP_FAILED
fi
