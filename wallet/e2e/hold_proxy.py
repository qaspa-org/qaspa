#!/usr/bin/env python3
"""TCP proxy for the wallet E2E: forwards a client to the node, but never forwards a client->node read larger than
<threshold> bytes (a transaction submission: a compact PQ input witness alone is 3,739 bytes). When it holds one, it
writes the file <held-flag> and keeps both connections open, so the client's submission never reaches the node and
never gets a reply.

With mode `drop-reply` the submission is forwarded instead: it reaches the node, and from then on nothing the node sends
on that connection (its reply included) reaches the client. Both connections stay open.

usage: hold_proxy.py <listen-port> <node-host:port> <threshold> <held-flag> [hold|drop-reply]
"""
import os
import socket
import sys
import threading


def pipe(src, dst, upstream, threshold, flag, mode, lost):
    try:
        while True:
            data = src.recv(65536)
            if not data:
                break
            if upstream and len(data) > threshold and not lost.is_set():
                if mode == "hold":
                    open(flag, "w").write(str(len(data)))
                    threading.Event().wait()  # hold forever
                lost.set()  # before forwarding: the node cannot answer before its reply is dropped
                dst.sendall(data)
                open(flag, "w").write(str(len(data)))
                continue
            if not upstream and lost.is_set():
                continue  # the node's reply, and everything after it, never reaches the client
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
    mode = sys.argv[5] if len(sys.argv) > 5 else "hold"
    if mode not in ("hold", "drop-reply"):
        raise SystemExit(__doc__)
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
        lost = threading.Event()  # per connection
        threading.Thread(target=pipe, args=(client, upstream, True, threshold, flag, mode, lost), daemon=True).start()
        threading.Thread(target=pipe, args=(upstream, client, False, threshold, flag, mode, lost), daemon=True).start()


if __name__ == "__main__":
    main()
