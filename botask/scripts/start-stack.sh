#!/bin/bash
set -euo pipefail
export PATH="$HOME/.bun/bin:$PATH"
cd "$HOME/botask"
# Convert .env to Unix LF
sed -i 's/\r$//' .env
# Also sync from Windows after converting there
grep -n 'SERVER_PORT=' .env | od -c | head -3
# Ensure ollama settings still good
grep -E '^(INTELLIGENCE_API_URL|TENANT_PACKAGE_DIR|OPENAI_BASE_URL|OPENBOT_SINGLE_USER)=' .env
sudo service docker start || true
bash scripts/start.sh 2>&1 | tee botask/start.log
echo START_SH_DONE
