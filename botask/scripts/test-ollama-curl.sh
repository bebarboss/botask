#!/bin/bash
set -euo pipefail
cd /home/botask/botask
echo "=== curl from server container ==="
docker compose exec -T server sh -c 'command -v curl; curl -sS -m 5 http://host.docker.internal:11434/api/tags | head -c 300; echo; curl -sS -m 5 -o /dev/null -w "%{http_code}\n" http://host.docker.internal:11434/api/tags'
echo "=== getent host.docker.internal ==="
docker compose exec -T server sh -c 'getent hosts host.docker.internal || cat /etc/hosts | grep docker || true'
