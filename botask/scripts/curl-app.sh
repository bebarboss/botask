#!/bin/bash
curl -s -o /dev/null -w 'local:%{http_code}\n' http://127.0.0.1:3010 || echo local-fail
ss -ltnp | grep 3010 || echo not-listening
