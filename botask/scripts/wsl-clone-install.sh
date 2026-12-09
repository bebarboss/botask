#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.bun/bin:$PATH"

WIN="/mnt/c/Users/blueb/Documents/botask"

if [ ! -d "$HOME/botask/.git" ]; then
  git clone https://github.com/bebarboss/OpenBot.git "$HOME/botask"
fi

cd "$HOME/botask"
git remote add upstream https://github.com/CopilotKit/openbot.git 2>/dev/null || true
git remote set-url upstream https://github.com/CopilotKit/openbot.git

rm -rf botask .cursor
cp -a "$WIN/botask" ./botask
mkdir -p .cursor/rules
cp -a "$WIN/.cursor/rules/botask.mdc" .cursor/rules/

if [ ! -f .env ]; then
  cp .env.example .env
fi

python3 <<'PY'
from pathlib import Path
import re, secrets, base64

p = Path(".env")
text = p.read_text()
repl = {
    "TENANT_PACKAGE_DIR": "../examples/personal",
    "OPENBOT_SINGLE_USER": "true",
    "OPENAI_API_KEY": "ollama",
    # WSL reaches Windows Ollama via localhost forwarding; containers use host.docker.internal
    "OPENAI_BASE_URL": "http://127.0.0.1:11434/v1",
    "OPENAI_CONTAINER_BASE_URL": "http://host.docker.internal:11434/v1",
    "COPILOTKIT_OPENAI_API": "chat",
    "DO_NOT_TRACK": "1",
    "OPENBOT_PRODUCT_TELEMETRY": "0",
}
lines = text.splitlines()
keys_done = set()
out = []
for line in lines:
    if "=" in line and not line.strip().startswith("#"):
        k = line.split("=", 1)[0]
        if k in repl:
            out.append(f"{k}={repl[k]}")
            keys_done.add(k)
            continue
    out.append(line)
for k, v in repl.items():
    if k not in keys_done:
        out.append(f"{k}={v}")
text = "\n".join(out) + "\n"
if "KEY_ENCRYPTION_KEY=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=" in text or not re.search(
    r"^KEY_ENCRYPTION_KEY=.+$", text, re.M
):
    key = base64.b64encode(secrets.token_bytes(32)).decode()
    text = re.sub(r"^KEY_ENCRYPTION_KEY=.*$", f"KEY_ENCRYPTION_KEY={key}", text, flags=re.M)
p.write_text(text)
print("env updated")
PY

echo "=== selected env ==="
grep -E '^(TENANT_PACKAGE_DIR|OPENBOT_SINGLE_USER|OPENAI_BASE_URL|OPENAI_CONTAINER_BASE_URL|OPENAI_API_KEY|COPILOTKIT_OPENAI_API|DO_NOT_TRACK|OPENBOT_PRODUCT_TELEMETRY)=' .env

echo "=== bun install ==="
bun install
echo WSL_BUN_INSTALL_DONE
