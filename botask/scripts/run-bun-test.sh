#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.bun/bin:$PATH"
cd "$HOME/botask"
echo "cwd=$(pwd) bun=$(bun --version)"
bun test 2>&1 | tee botask/baseline-bun-test.txt
echo "BUN_TEST_EXIT=${PIPESTATUS[0]}"
