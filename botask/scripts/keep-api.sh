#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.bun/bin:$PATH"
cd "$HOME/botask"
sed -i 's/\r$//' .env

sudo service docker start || true
sleep 2

# Pin image tag the same way scripts/start.sh does
if [ -f backend-images.env ]; then
  # shellcheck disable=SC1091
  set -a
  # strip CR if any
  sed -i 's/\r$//' backend-images.env || true
  # export KEY=VALUE lines
  while IFS= read -r line; do
    case "$line" in
      ''|\#*) continue ;;
      *=*) export "$line" ;;
    esac
  done < backend-images.env
  set +a
fi
export OPENBOT_BACKEND_TAG="${OPENBOT_BACKEND_TAG:-main}"
echo "OPENBOT_BACKEND_TAG=$OPENBOT_BACKEND_TAG"

# Prefer start.sh which knows the full stack; keep this shell alive after.
bash scripts/start.sh
echo KEEP_API_READY

while true; do
  curl -s -o /dev/null -w 'health:%{http_code}\n' http://127.0.0.1:3001/health || echo health:down
  sleep 30
done
