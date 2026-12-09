#!/bin/bash
export PATH="$HOME/.bun/bin:$PATH"
f=/home/botask/botask/botask/baseline-bun-test.txt
echo "lines=$(wc -l < "$f")"
tail -40 "$f"
echo "===="
# also copy to windows path
cp "$f" /mnt/c/Users/blueb/Documents/botask/botask/baseline-bun-test.txt || true
