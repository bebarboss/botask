#!/bin/bash
docker compose -f /home/botask/botask/docker-compose.yml logs --tail=40 server 2>&1 | tail -40
