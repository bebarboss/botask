#!/bin/sh
cd /home/botask/botask
docker exec botask-server-1 bun -e 'fetch("http://172.18.0.1:11435/v1/models").then(r=>r.text()).then(t=>console.log(t)).catch(e=>console.error(String(e)))'
