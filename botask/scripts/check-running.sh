#!/bin/bash
docker ps --format 'table {{.Names}}\t{{.Status}}\t{{.Ports}}' | head -30
curl -s -o /dev/null -w 'app:%{http_code}\n' http://127.0.0.1:3010 || true
curl -s -o /dev/null -w 'api:%{http_code}\n' http://127.0.0.1:3001/ || true
