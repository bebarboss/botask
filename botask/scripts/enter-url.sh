#!/bin/bash
set -euo pipefail
cd "$HOME/botask"
tok=$(grep '^OPENBOT_INSTALL_TOKEN=' .env | cut -d= -f2- | tr -d '\r')
echo "http://127.0.0.1:3010/api/install/enter?token=${tok}&to=/" > /tmp/openbot-enter.url
echo URL_WRITTEN
