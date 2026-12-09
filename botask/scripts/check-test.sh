#!/bin/bash
ps aux | grep -E '[b]un test|[b]un-test' || true
wc -l /home/botask/botask/botask/baseline-bun-test.txt 2>/dev/null || echo no-file
tail -5 /home/botask/botask/botask/baseline-bun-test.txt 2>/dev/null || true
