#!/usr/bin/env python3
"""Listen on compose gateways :11435 and forward to Windows Ollama :11434."""
from __future__ import annotations

import socket
import threading

LISTEN_HOSTS = ("172.18.0.1", "172.19.0.1", "172.20.0.1", "172.17.0.1")
LISTEN_PORT = 11435
TARGET = ("127.0.0.1", 11434)
BUF = 65536


def pipe(a: socket.socket, b: socket.socket) -> None:
    # Model load + long generations can idle >60s; keep the socket alive.
    a.settimeout(None)
    try:
        while True:
            data = a.recv(BUF)
            if not data:
                break
            b.sendall(data)
    except OSError:
        pass
    finally:
        for s in (a, b):
            try:
                s.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass


def handle(client: socket.socket) -> None:
    try:
        upstream = socket.create_connection(TARGET, timeout=30)
    except OSError:
        client.close()
        return
    # Large system prompts (tools) need bigger buffers / no short idle cutoffs.
    for s in (client, upstream):
        try:
            s.setsockopt(socket.SOL_SOCKET, socket.SO_KEEPALIVE, 1)
            s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        except OSError:
            pass
    t1 = threading.Thread(target=pipe, args=(client, upstream), daemon=True)
    t2 = threading.Thread(target=pipe, args=(upstream, client), daemon=True)
    t1.start()
    t2.start()
    t1.join()
    t2.join()
    client.close()
    upstream.close()


def serve(host: str) -> None:
    srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind((host, LISTEN_PORT))
    srv.listen(64)
    print(f"listen {host}:{LISTEN_PORT}", flush=True)
    while True:
        client, _ = srv.accept()
        threading.Thread(target=handle, args=(client,), daemon=True).start()


def main() -> None:
    ok = 0
    for host in LISTEN_HOSTS:
        try:
            threading.Thread(target=serve, args=(host,), daemon=True).start()
            ok += 1
        except OSError as e:
            print(f"skip {host}: {e}", flush=True)
    if ok == 0:
        raise SystemExit("no listen sockets")
    threading.Event().wait()


if __name__ == "__main__":
    main()
