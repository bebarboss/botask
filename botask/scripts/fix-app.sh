#!/bin/bash
set -euo pipefail
export PATH="$HOME/.bun/bin:$PATH"
cd "$HOME/botask"
echo "=== processes ==="
ps aux | grep -E '[b]un|[n]ode|vite|3010' | head -20 || true
echo "=== app log tail ==="
ls -lt .logs | head -10
tail -50 .logs/app.log 2>/dev/null || tail -50 .logs/*app* 2>/dev/null || ls .logs
echo "=== listen ==="
ss -ltnp | grep -E '3010|3001' || netstat -ltnp 2>/dev/null | grep -E '3010|3001' || true
echo "=== restart app via start ==="
# start.sh should be idempotent
bash scripts/start.sh 2>&1 | tee -a botask/start.log | tail -40
ss -ltnp | grep 3010 || true
curl -s -o /dev/null -w 'app:%{http_code}\n' http://127.0.0.1:3010 || true
echo APP_CHECK_DONE
