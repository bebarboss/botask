#!/usr/bin/env bash
set -euo pipefail
command -v socat || true
command -v ncat || true
command -v nc || true
python3 - <<'PY'
import socket
s = socket.socket()
try:
    s.bind(("172.17.0.1", 11435))
    print("bind-ok-as-user")
except Exception as e:
    print("bind-fail", e)
finally:
    s.close()
PY
