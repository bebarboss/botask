#!/usr/bin/env bash
set -euo pipefail
cd /home/botask/botask

echo "PWD=$(pwd)"
docker inspect botask-server-1 --format '{{range .NetworkSettings.Networks}}{{.Gateway}}{{end}}'
echo "--- logs ---"
docker logs botask-server-1 --tail 100 2>&1 | grep -iE 'openai|ollama|11434|11435|model.provider|provider|ECONNREFUSED|fetch failed|status code|chat/completions' | tail -50 || true
echo "--- env in container ---"
docker exec botask-server-1 printenv OPENAI_BASE_URL || true
echo "--- proxy procs ---"
pgrep -af ollama-docker-proxy || true
ss -ltn | grep 11435 || true
