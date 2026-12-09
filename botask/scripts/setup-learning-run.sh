#!/bin/bash
set -euo pipefail
export PATH="$HOME/.bun/bin:$PATH"
cd "$HOME/botask"
bun scripts/setup-learning.ts
echo SETUP_LEARNING_DONE
