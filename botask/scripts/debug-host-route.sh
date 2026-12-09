#!/bin/bash
set -euo pipefail
cd /home/botask/botask
echo "=== from WSL host ==="
curl -sS -m 3 -o /dev/null -w "wsl-localhost:%{http_code}\n" http://127.0.0.1:11434/api/tags || echo wsl-localhost-fail
echo "=== host.docker.internal resolves to ==="
docker compose exec -T server getent hosts host.docker.internal || docker compose exec -T server cat /etc/hosts | grep -i host.docker || true
echo "=== docker bridge gateway ==="
docker network inspect bridge -f '{{range .IPAM.Config}}{{.Gateway}}{{end}}' 2>/dev/null || true
GW=$(docker compose exec -T server sh -c "ip route | awk '/default/ {print \$3; exit}'")
echo "server default gw=$GW"
echo "=== try gateway ==="
docker compose exec -T server sh -c "curl -sS -m 3 -o /dev/null -w '%{http_code}\n' http://$GW:11434/api/tags || true"
echo "=== try 172.17.0.1 ==="
docker compose exec -T server sh -c 'curl -sS -m 3 -o /dev/null -w "%{http_code}\n" http://172.17.0.1:11434/api/tags || true'
# Windows host IP via powershell from /mnt
