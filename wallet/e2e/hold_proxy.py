#!/usr/bin/env python3
"""TCP proxy for the wallet E2E: forwards a client to the node, but never forwards a client->node read larger than
<threshold> bytes (a transaction submission: a compact PQ input witness alone is 3,739 bytes). When it holds one, it
writes the file <held-flag> and keeps both connections open, so the client's submission never reaches the node and
never gets a reply.

usage: hold_proxy.py <listen-port> <node-host:port> <threshold> <held-flag>
"""
import os
import socket
import sys
import threading


def pipe(src, dst, upstream, threshold, flag):
    try:
        while True:
            data = src.recv(65536)
            if not data:
                break
            if upstream and len(data) > threshold:
                open(flag, "w").write(str(len(data)))
                threading.Event().wait()  # hold forever
            dst.sendall(data)
    except OSError:
        pass
    finally:
        for s in (src, dst):
            try:
                s.close()
            except OSError:
                pass


def main():
    port, node, threshold, flag = int(sys.argv[1]), sys.argv[2], int(sys.argv[3]), sys.argv[4]
    host, node_port = node.rsplit(":", 1)
    server = socket.socket()
    server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    server.bind((os.getenv("QASPA_PROXY_LISTEN_HOST", "127.0.0.1"), port))
    server.listen()
    while True:
        client, _ = server.accept()
        try:
            upstream = socket.create_connection((host, int(node_port)))
        except OSError:
            # The resumed node can still be starting. A failed probe must not kill the listener.
            client.close()
            continue
        threading.Thread(target=pipe, args=(client, upstream, True, threshold, flag), daemon=True).start()
        threading.Thread(target=pipe, args=(upstream, client, False, threshold, flag), daemon=True).start()


if __name__ == "__main__":
    main()
