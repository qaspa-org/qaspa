#!/usr/bin/env bash
# Fit-only bootstrap on a disposable Ubuntu 24.04 host (run as root). It places node binaries in
# a versioned read-only node-bin directory, installs the helper, config, unit and Cockpit page.
# The product installer (Goal step 3) consumes the verified Services release bundle instead.
set -euo pipefail
usage() { echo "usage: $0 --bin-dir DIR --commit SHA --repo DIR" >&2; exit 2; }
while [ $# -gt 0 ]; do
    case "$1" in
        --bin-dir) BIN_DIR=$2; shift 2 ;;
        --commit) COMMIT=$2; shift 2 ;;
        --repo) REPO=$2; shift 2 ;;
        *) usage ;;
    esac
done
[ -n "${BIN_DIR:-}" ] && [ -n "${COMMIT:-}" ] && [ -n "${REPO:-}" ] || usage
[[ "$COMMIT" =~ ^[0-9a-f]{40}$ ]] || { echo "commit must be a full SHA" >&2; exit 2; }
[ "$(id -u)" = 0 ] || { echo "run as root" >&2; exit 2; }

NODE_BIN=/opt/qaspa/node-bin/$COMMIT
id qaspa >/dev/null 2>&1 || useradd --system --home-dir /var/lib/qaspa --no-create-home --shell /usr/sbin/nologin qaspa

if [ -e "$NODE_BIN" ]; then
    (cd "$NODE_BIN" && sha256sum --strict --quiet -c SHA256SUMS)
else
    install -d -o root -g root -m 0755 /opt/qaspa /opt/qaspa/node-bin
    tmp=$(mktemp -d "$NODE_BIN.XXXXXX")
    install -m 0555 "$BIN_DIR/kaspad" "$BIN_DIR/miner-agent" "$tmp/"
    (cd "$tmp" && sha256sum kaspad miner-agent > SHA256SUMS && chmod 0444 SHA256SUMS)
    chmod 0555 "$tmp"
    mv "$tmp" "$NODE_BIN"
fi

install -o root -g root -m 0755 "$BIN_DIR/qaspa-operator" /usr/local/bin/qaspa-operator
install -d -o root -g root -m 0755 /var/lib/qaspa /var/lib/qaspa-operator /etc/qaspa
install -d -o qaspa -g qaspa -m 0750 /var/lib/qaspa/node
install -o root -g root -m 0644 "$REPO/operator/fit/operator.json" /etc/qaspa/operator.json

payout=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["payout_address"])' "$REPO/testing/fixtures/pq_mining_h2_payout.json")
sed "s|@NODE_BIN@|$NODE_BIN|g" "$REPO/operator/systemd/qaspa-node.service" > /etc/systemd/system/qaspa-node.service
sed -e "s|@NODE_BIN@|$NODE_BIN|g" -e "s|@PAYOUT@|$payout|g" "$REPO/operator/fit/qaspa-fit-miner.service" > /etc/systemd/system/qaspa-fit-miner.service
chmod 0644 /etc/systemd/system/qaspa-node.service /etc/systemd/system/qaspa-fit-miner.service

rm -rf /usr/local/share/cockpit/qaspa
install -d -m 0755 /usr/local/share/cockpit/qaspa
install -m 0644 "$REPO"/operator/cockpit/qaspa/* /usr/local/share/cockpit/qaspa/

systemctl daemon-reload
systemctl enable --now qaspa-node.service
systemctl enable --now qaspa-fit-miner.service
echo "installed node-bin=$NODE_BIN helper=/usr/local/bin/qaspa-operator cockpit=/usr/local/share/cockpit/qaspa"
