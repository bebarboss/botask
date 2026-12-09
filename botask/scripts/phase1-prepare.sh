#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.bun/bin:$PATH"
ROOT="/mnt/c/Users/blueb/Documents/botask"
cd "$ROOT"

if [ ! -f .env ]; then
  cp .env.example .env
fi

# Personal tenant (not fintech)
sed -i 's|^TENANT_PACKAGE_DIR=.*|TENANT_PACKAGE_DIR=../examples/personal|' .env

# Single-user + telemetry off early (phase 2 defaults, safe for phase 1)
if grep -q '^OPENBOT_SINGLE_USER=' .env; then
  sed -i 's|^OPENBOT_SINGLE_USER=.*|OPENBOT_SINGLE_USER=true|' .env
else
  echo 'OPENBOT_SINGLE_USER=true' >> .env
fi

# KEY_ENCRYPTION_KEY
if grep -q '^KEY_ENCRYPTION_KEY=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=$' .env \
  || ! grep -q '^KEY_ENCRYPTION_KEY=.\+' .env; then
  KEY="$(openssl rand -base64 32)"
  sed -i "s|^KEY_ENCRYPTION_KEY=.*|KEY_ENCRYPTION_KEY=${KEY}|" .env
fi

# Ollama defaults for phase 3 (also ok for phase 1 chat once models exist)
# Windows host Ollama from Linux containers:
# host.docker.internal; from WSL host process use host gateway.
grep -q '^OPENAI_BASE_URL=' .env && sed -i 's|^OPENAI_BASE_URL=.*|OPENAI_BASE_URL=http://localhost:11434/v1|' .env \
  || echo 'OPENAI_BASE_URL=http://localhost:11434/v1' >> .env
grep -q '^OPENAI_CONTAINER_BASE_URL=' .env && sed -i 's|^#\?OPENAI_CONTAINER_BASE_URL=.*|OPENAI_CONTAINER_BASE_URL=http://host.docker.internal:11434/v1|' .env \
  || echo 'OPENAI_CONTAINER_BASE_URL=http://host.docker.internal:11434/v1' >> .env
grep -q '^OPENAI_API_KEY=' .env && sed -i 's|^OPENAI_API_KEY=.*|OPENAI_API_KEY=ollama|' .env \
  || echo 'OPENAI_API_KEY=ollama' >> .env
grep -q '^COPILOTKIT_OPENAI_API=' .env && sed -i 's|^#\?COPILOTKIT_OPENAI_API=.*|COPILOTKIT_OPENAI_API=chat|' .env \
  || echo 'COPILOTKIT_OPENAI_API=chat' >> .env

# Telemetry defaults
grep -q '^DO_NOT_TRACK=' .env && sed -i 's|^DO_NOT_TRACK=.*|DO_NOT_TRACK=1|' .env || echo 'DO_NOT_TRACK=1' >> .env
grep -q '^OPENBOT_PRODUCT_TELEMETRY=' .env && sed -i 's|^OPENBOT_PRODUCT_TELEMETRY=.*|OPENBOT_PRODUCT_TELEMETRY=0|' .env || echo 'OPENBOT_PRODUCT_TELEMETRY=0' >> .env

echo "=== key settings ==="
grep -E '^(TENANT_PACKAGE_DIR|OPENBOT_SINGLE_USER|OPENAI_BASE_URL|OPENAI_CONTAINER_BASE_URL|OPENAI_API_KEY|COPILOTKIT_OPENAI_API|DO_NOT_TRACK|OPENBOT_PRODUCT_TELEMETRY|KEY_ENCRYPTION_KEY)=' .env | sed 's/KEY_ENCRYPTION_KEY=.*/KEY_ENCRYPTION_KEY=(set)/'

echo "=== bun install ==="
bun install

echo PHASE1_PREPARE_DONE
