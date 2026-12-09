#!/usr/bin/env bash
set -euo pipefail
cd ~/botask

echo "=== sync scripts from Windows ==="
mkdir -p scripts
cp /mnt/c/Users/blueb/Documents/botask/botask/scripts/ollama-docker-proxy.py scripts/ || \
  cp /mnt/c/Users/blueb/Documents/botask/scripts/ollama-docker-proxy.py scripts/ 2>/dev/null || true
sed -i 's/\r$//' scripts/ollama-docker-proxy.py

echo "=== start proxy ==="
pkill -f ollama-docker-proxy.py || true
sleep 1
nohup python3 scripts/ollama-docker-proxy.py >/tmp/ollama-docker-proxy.log 2>&1 &
sleep 1
cat /tmp/ollama-docker-proxy.log || true
ss -ltn | grep 11435 || true

echo "=== patch .env ==="
# Prefer Windows Documents .env if that's what compose uses; also patch ~/botask/.env
for ENVFILE in .env /mnt/c/Users/blueb/Documents/botask/.env; do
  if [ -f "$ENVFILE" ]; then
    sed -i 's|^OPENAI_CONTAINER_BASE_URL=.*|OPENAI_CONTAINER_BASE_URL=http://172.18.0.1:11435/v1|' "$ENVFILE"
    # also try other bridge gateways if 172.18 isn't the compose network
    grep -E '^(OPENAI_BASE_URL|OPENAI_CONTAINER_BASE_URL)=' "$ENVFILE" || true
  fi
done

echo "=== detect bridge IPs ==="
ip -4 addr show | grep -E '172\.(1[7-9]|20)\.0\.1' || true
docker network inspect botask_default 2>/dev/null | grep -E '"Gateway"|"Subnet"' || \
  docker network ls --format '{{.Name}}' | while read n; do
    echo "NET $n"
    docker network inspect "$n" 2>/dev/null | grep -E '"Gateway"|"Subnet"' || true
  done

GATEWAY=$(docker network inspect botask_default -f '{{(index .IPAM.Config 0).Gateway}}' 2>/dev/null || true)
if [ -z "$GATEWAY" ]; then
  GATEWAY=$(docker inspect botask-server-1 -f '{{range $k,$v := .NetworkSettings.Networks}}{{$v.Gateway}}{{end}}' 2>/dev/null || true)
fi
echo "GATEWAY=$GATEWAY"
if [ -n "$GATEWAY" ] && [ "$GATEWAY" != "172.18.0.1" ]; then
  sed -i "s|^OPENAI_CONTAINER_BASE_URL=.*|OPENAI_CONTAINER_BASE_URL=http://${GATEWAY}:11435/v1|" .env
  sed -i "s|^OPENAI_CONTAINER_BASE_URL=.*|OPENAI_CONTAINER_BASE_URL=http://${GATEWAY}:11435/v1|" /mnt/c/Users/blueb/Documents/botask/.env 2>/dev/null || true
  grep OPENAI_CONTAINER_BASE_URL .env
fi

echo "=== host ollama ==="
curl -sS -m 3 -o /tmp/tags.json -w "host11434:%{http_code}\n" http://127.0.0.1:11434/api/tags || true
head -c 200 /tmp/tags.json; echo

echo "=== proxy from host ==="
curl -sS -m 3 -o /dev/null -w "proxy:${GATEWAY:-172.18.0.1}:%{http_code}\n" "http://${GATEWAY:-172.18.0.1}:11435/api/tags" || true

echo "=== recreate server with new env ==="
# load backend images if present
set -a
[ -f backend-images.env ] && . ./backend-images.env
set +a
# empty SERVER_APP_PORT so Windows Vite can keep 3010
export SERVER_APP_PORT=
docker compose up -d --force-recreate --no-deps server
sleep 5
docker compose ps server
docker compose exec -T server printenv OPENAI_BASE_URL || true

echo "=== curl from server container ==="
URL=$(docker compose exec -T server printenv OPENAI_BASE_URL | tr -d '\r')
echo "container OPENAI_BASE_URL=$URL"
BASE=${URL%/v1}
docker compose exec -T server sh -c "wget -qO- -T 5 ${BASE}/api/tags 2>/dev/null | head -c 300 || curl -sS -m 5 ${BASE}/api/tags | head -c 300" || true
echo
docker compose exec -T server sh -c "wget -qO- -T 15 --header='Content-Type: application/json' --post-data='{\"model\":\"gemma3:4b\",\"messages\":[{\"role\":\"user\",\"content\":\"hi\"}],\"max_tokens\":16}' ${URL}/chat/completions 2>/dev/null | head -c 500 || curl -sS -m 15 ${URL}/chat/completions -H 'Content-Type: application/json' -d '{\"model\":\"gemma3:4b\",\"messages\":[{\"role\":\"user\",\"content\":\"hi\"}],\"max_tokens\":16}' | head -c 500" || true
echo

echo "=== recent server logs ==="
docker logs botask-server-1 --tail 40 2>&1
