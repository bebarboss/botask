#!/usr/bin/env bash
set -euo pipefail
for i in $(seq 1 20); do
  code=$(curl -sS -m 2 -o /dev/null -w '%{http_code}' http://127.0.0.1:3001/health || echo 0)
  echo "${i}:${code}"
  if [[ "${code}" == "200" ]]; then
    exit 0
  fi
  sleep 2
done
exit 1
