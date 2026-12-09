#!/usr/bin/env bash
set -euo pipefail
cd /home/botask/botask
echo "=== proxy log ==="
cat /tmp/ollama-docker-proxy.log || true
echo "=== listening ==="
ss -ltnp | grep 11434 || netstat -ltnp 2>/dev/null | grep 11434 || true
echo "=== container networks ==="
docker compose exec -T server sh -c 'cat /etc/hosts | grep -i docker; echo ---; cat /etc/resolv.conf'
echo "=== compose networks ==="
docker inspect "$(docker compose ps -q server)" --format '{{json .NetworkSettings.Networks}}' | python3 -m json.tool | head -80
echo "=== try each gateway-like IP ==="
for ip in 172.17.0.1 172.18.0.1 172.19.0.1 172.20.0.1; do
  code=$(docker compose exec -T server sh -c "curl -sS -m 2 -o /dev/null -w '%{http_code}' http://$ip:11434/api/tags" || echo fail)
  echo "$ip -> $code"
done
