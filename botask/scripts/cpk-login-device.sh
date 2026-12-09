#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.bun/bin:$PATH"
cd "$HOME/botask"
echo "Starting CopilotKit device login (OpenBot mode)..."
npx --yes copilotkit@latest login --device --mode openbot
echo CPK_LOGIN_DONE
whoami_out="$(npx --yes copilotkit@latest whoami 2>&1 || true)"
echo "$whoami_out"
