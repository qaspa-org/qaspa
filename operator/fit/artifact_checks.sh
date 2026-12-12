#!/usr/bin/env bash
# Node-role artifact, bootstrap and install-ownership checks on the fit VM (operator contract v1 §A/§B/§E/§F).
# Run as the test controller (runner user) with sudo -n available:
#   artifact_checks.sh pre  EVIDENCE TAR SEAL COMMIT   fresh host, before the documented bootstrap
#   artifact_checks.sh post EVIDENCE TAR SEAL COMMIT   after the bootstrap, node and fixture miner running
# The verifier is taken from this checkout (operator/release/verify-node-role.sh), as in the CI bootstrap.
# Every case records its observations as JSON lines in $EVIDENCE/artifact-checks.jsonl and a PASS/FAIL line
# in $EVIDENCE/artifact-checks.log; the first failure stops the script. Only fixtures this script created
# are removed, and only while they are still exactly what it created.
set -euo pipefail
MODE=${1:?usage: artifact_checks.sh pre|post EVIDENCE TAR SEAL COMMIT}
EVIDENCE=${2:?evidence dir}
TAR=${3:?node-role tar}
SEAL=${4:?expected seal}
COMMIT=${5:?expected commit}
REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
VERIFY=$REPO/operator/release/verify-node-role.sh
BUILD=$REPO/operator/release/build-node-role.py
PROFILE=pq-devnet
H=/usr/local/bin/qaspa-operator
UNIT=qaspa-node.service
UNIT_FILE=/etc/systemd/system/$UNIT
APPDIR=/var/lib/qaspa/node
INSTANCE=/var/lib/qaspa-operator/instance.json
NODE_ENV=/etc/qaspa/node.env
NODE_ENV_PREV=/etc/qaspa/node.env.prev
COCKPIT=/usr/local/share/cockpit/qaspa
NODE_BIN=/opt/qaspa/node-bin/$COMMIT

mkdir -p "$EVIDENCE"
JSONL=$EVIDENCE/artifact-checks.jsonl
log() { echo "$*" | tee -a "$EVIDENCE/artifact-checks.log"; }
pass() { log "PASS [$MODE] $*"; }
fail() { log "FAIL [$MODE] $*"; exit 1; }
[[ "$MODE" == pre || "$MODE" == post ]] || fail "mode must be pre or post"
[[ "$SEAL" =~ ^[0-9a-f]{64}$ ]] || fail "seal must be 64 lowercase hex"
[[ "$COMMIT" =~ ^[0-9a-f]{40}$ ]] || fail "commit must be a full 40-hex SHA"
[ -f "$TAR" ] && [ -f "$VERIFY" ] || fail "missing tar $TAR or verifier $VERIFY"
TAR=$(cd "$(dirname "$TAR")" && pwd)/$(basename "$TAR")

# obs CASE KEY VALUE [KEY VALUE ...]: one JSON line; a VALUE that is a JSON object/array is embedded as JSON.
obs() {
    python3 -I -c 'import json,sys
a=sys.argv[1:]; rec={"mode":a[0],"case":a[1]}
for k,v in zip(a[2::2],a[3::2]):
    try: rec[k]=json.loads(v) if v[:1] in "{[" and v else v
    except ValueError: rec[k]=v
print(json.dumps(rec, sort_keys=True))' "$MODE" "$@" >> "$JSONL"
}
# field PATH: a dotted path in a JSON document on stdin (a whole file, or the last line of helper output).
field() { python3 -I -c 'import json,sys
t=sys.stdin.read().strip()
try: v=json.loads(t) if t else {}
except ValueError: v=json.loads(t.splitlines()[-1])
for k in sys.argv[1].split("."): v = v.get(k) if isinstance(v, dict) else None
print("" if v is None else (json.dumps(v) if isinstance(v, (bool, list, dict)) else v))' "$1"; }
inv() { systemctl show "$UNIT" -p InvocationID --value; }
active() { systemctl show "$UNIT" -p ActiveState --value; }
new_id() { cat /proc/sys/kernel/random/uuid; }
present() { sudo -n test -e "$1" || sudo -n test -L "$1"; }
rsha() { sudo -n cat "$1" | sha256sum | cut -c1-64; }

# Scratch root for every DEST, extraction and re-sealed tar of this run; removed on exit.
SCR=$(mktemp -d /var/tmp/qaspa-fit-artifact.XXXXXXXX)
chmod 0755 "$SCR"
CLEANUPS=()
cleanup() {
    local i
    for ((i = ${#CLEANUPS[@]} - 1; i >= 0; i--)); do eval "${CLEANUPS[$i]}" || log "cleanup step failed: ${CLEANUPS[$i]}"; done
    if [[ "$SCR" == /var/tmp/qaspa-fit-artifact.* ]] && [ -d "$SCR" ]; then
        sudo -n chmod -R u+w "$SCR" && sudo -n rm -rf -- "$SCR"
    fi
}
trap cleanup EXIT
mkdir "$SCR/tool"
cat > "$SCR/tool/tartool.py" <<'PY'
"""Fixture tar operations for artifact_checks.sh (stdlib only, never imports from the artifact)."""
import hashlib, io, json, os, sys, tarfile

PROFILE_SOURCES = ("testing/fixtures/pq_genesis_reference.py", "consensus/core/src/config/genesis.rs",
                   "consensus/core/src/config/params.rs", "kaspad/src/daemon.rs", "kaspad/src/args.rs")


def norm(name):
    while name.startswith("./"):
        name = name[2:]
    return name


def read_members(src):
    with tarfile.open(src, "r:") as t:
        out = []
        for m in t.getmembers():
            out.append((m, t.extractfile(m).read() if m.isreg() else None))
        return out


def copy(src, dst, flip=None, add=None):
    """Re-tar SRC into DST, flipping one bit of FLIP's middle byte and/or appending an unlisted file ADD."""
    members = read_members(src)
    report = {"src": src, "dst": dst}
    with tarfile.open(dst, "w:", format=tarfile.PAX_FORMAT) as out:
        for m, data in members:
            info = tarfile.TarInfo(m.name)
            info.type, info.mode, info.mtime = m.type, m.mode, m.mtime
            info.uid, info.gid, info.uname, info.gname = m.uid, m.gid, m.uname, m.gname
            if m.isreg():
                if flip is not None and norm(m.name) == flip:
                    data = bytearray(data)
                    offset = len(data) // 2
                    report.update(flipped=flip, offset=offset, before=data[offset])
                    data[offset] ^= 0x01
                    report["after"] = data[offset]
                    data = bytes(data)
                info.size = len(data)
                out.addfile(info, io.BytesIO(data))
            else:
                out.addfile(info)
        if add is not None:
            prefix = "./" if members and members[0][0].name.startswith("./") else ""
            payload = b"fit fixture: a file not listed in artifact-inputs.sha256\n"
            info = tarfile.TarInfo(prefix + add)
            info.mode, info.mtime, info.size = 0o644, members[0][0].mtime, len(payload)
            out.addfile(info, io.BytesIO(payload))
            report["added"] = add
    if flip is not None and "flipped" not in report:
        raise SystemExit(f"{flip} not in {src}")
    print(json.dumps(report))


def extract(src, dest):
    """Plain extraction of regular files and directories only (fixture editing, not verification)."""
    os.makedirs(dest)
    for m, data in read_members(src):
        name = norm(m.name)
        if not name or name.startswith("/") or ".." in name.split("/") or not (m.isreg() or m.isdir()):
            raise SystemExit(f"unexpected member {m.name!r}")
        path = os.path.join(dest, name)
        if m.isdir():
            os.makedirs(path, exist_ok=True)
            continue
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as f:
            f.write(data)
        os.chmod(path, 0o755 if m.mode & 0o111 else 0o644)
    print(json.dumps({"extracted": src, "dest": dest}))


def seal(src):
    for m, data in read_members(src):
        if norm(m.name) == "artifact-inputs.sha256":
            print(hashlib.sha256(data).hexdigest())
            return
    raise SystemExit("no artifact-inputs.sha256")


def dump(path, value, sort_keys):
    with open(path) as f:
        newline = f.read().endswith("\n")
    with open(path, "w") as f:
        f.write(json.dumps(value, indent=2, sort_keys=sort_keys) + ("\n" if newline else ""))


def load(path):
    with open(path) as f:
        return json.load(f)


def profile_digest(root, genesis):
    inputs = {}
    with open(os.path.join(root, "source-inputs.sha256")) as f:
        for line in f:
            digest, _, path = line.rstrip("\n").partition("  ")
            inputs[path] = digest
    blob = json.dumps({"genesis": genesis, "sources": {p: inputs[p] for p in PROFILE_SOURCES}},
                      sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(blob).hexdigest()


def flip_hex(value):
    return value[:-1] + ("0" if value[-1] != "0" else "1")


def set_operator_profile(root, value):
    path = os.path.join(root, "release-manifest.json")
    manifest = load(path)
    before = manifest["profile"]["operator_profile"]
    manifest["profile"]["operator_profile"] = value
    dump(path, manifest, sort_keys=False)
    print(json.dumps({"operator_profile": [before, value]}))


def find_key(obj, key, trail=()):
    if isinstance(obj, dict):
        for k, v in obj.items():
            if k == key and isinstance(v, str):
                yield trail + (k,)
            yield from find_key(v, key, trail + (k,))


def mutate_chain(root):
    """Change chain_id consistently in genesis.json and the manifest and recompute the profile digest."""
    gpath, mpath = os.path.join(root, "genesis.json"), os.path.join(root, "release-manifest.json")
    genesis, manifest = load(gpath), load(mpath)
    report = {"original_digest_recomputes": profile_digest(root, genesis) == manifest["profile"]["digest"]}
    paths = list(find_key(genesis, "chain_id"))
    if not paths:
        raise SystemExit("genesis.json has no chain_id field")
    old = manifest["profile"]["chain_id"]
    new = flip_hex(old)
    for trail in paths:
        node = genesis
        for k in trail[:-1]:
            node = node[k]
        if node[trail[-1]] == old:
            node[trail[-1]] = new
    manifest["profile"]["chain_id"] = new
    manifest["profile"]["digest"] = profile_digest(root, genesis)
    dump(gpath, genesis, sort_keys=True)
    dump(mpath, manifest, sort_keys=False)
    report.update(chain_id=[old, new], genesis_paths=[".".join(t) for t in paths], digest=manifest["profile"]["digest"])
    print(json.dumps(report))


def fake_commit(root, commit, fake):
    """Present the same payload as another source commit (source.txt, manifest, source-tree.txt if it names it)."""
    changed = []
    for name in ("source.txt", "source-tree.txt"):
        path = os.path.join(root, name)
        with open(path) as f:
            text = f.read()
        if commit in text:
            with open(path, "w") as f:
                f.write(text.replace(commit, fake))
            changed.append(name)
    mpath = os.path.join(root, "release-manifest.json")
    manifest = load(mpath)
    manifest["source"]["commit"] = fake
    dump(mpath, manifest, sort_keys=False)
    changed.append("release-manifest.json")
    print(json.dumps({"fake_commit": fake, "changed": changed}))


if __name__ == "__main__":
    cmd, args = sys.argv[1], sys.argv[2:]
    if cmd == "copy":
        opts = dict(zip(args[2::2], args[3::2]))
        copy(args[0], args[1], flip=opts.get("--flip"), add=opts.get("--add"))
    elif cmd == "extract":
        extract(*args)
    elif cmd == "seal":
        seal(*args)
    elif cmd == "set-operator-profile":
        set_operator_profile(*args)
    elif cmd == "mutate-chain":
        mutate_chain(*args)
    elif cmd == "fake-commit":
        fake_commit(*args)
    else:
        raise SystemExit(f"unknown command {cmd}")
PY
tool() { python3 -I "$SCR/tool/tartool.py" "$@"; }

# verify CASE TAR DEST SEAL COMMIT [PROFILE] -> code/out/err/reason; recorded in the evidence.
verify() {
    local case=$1
    shift
    set +e
    out=$(sudo -n bash "$VERIFY" "$@" 2>"$SCR/verify.err")
    code=$?
    set -e
    err=$(cat "$SCR/verify.err")
    reason=$(grep -o 'NODE_ROLE=REJECTED.*' <<<"$err" | tail -n 1 || true)
    # The verifier appends "; TAR is not node role C with seal S; DEST removed"; match only the reason before it.
    reason_core=${reason%%"; $1 is not node role"*}
    verified_line=$(grep -o '^NODE_ROLE=VERIFIED.*' <<<"$out" | tail -n 1 || true)
    obs "$case" step verify argv "$(python3 -I -c 'import json,sys; print(json.dumps(sys.argv[1:]))' "$@")" exit "$code" \
        verified "$verified_line" rejected "$reason" stderr_tail "$(tail -n 5 <<<"$err")"
}
# helper_install CASE DEST SEAL COMMIT [extra args]: the bootstrap install step, run from DEST (§E/§F).
helper_install() {
    local case=$1 dest=$2 seal=$3 commit=$4
    shift 4
    set +e
    out=$(sudo -n "$dest/built-cli/qaspa-operator" install --from "$dest" --expect-seal "$seal" --expect-commit "$commit" "$@" \
        2>"$SCR/install.err")
    code=$?
    set -e
    obs "$case" step install dest "$dest" expect_seal "$seal" expect_commit "$commit" exit "$code" \
        result "$(tail -n 1 <<<"$out")" stderr_tail "$(tail -n 5 "$SCR/install.err")"
}
expect_verified() { # CASE DEST SEAL COMMIT
    [ "$code" = 0 ] && [[ "$verified_line" == "NODE_ROLE=VERIFIED $4 profile "*" operator_profile $PROFILE seal $3 db "* ]] || fail "$1: verification of the genuine artifact failed: $code $verified_line $err"
    [ -z "$(sudo -n find "$2" -perm /0222 -print -quit)" ] || fail "$1: verified DEST $2 is writable"
}
rm_dest() { [[ "$1" == "$SCR"/* ]] && { sudo -n chmod -R u+w "$1" 2>/dev/null || true; sudo -n rm -rf -- "$1"; }; }
refused() { # install refusal: non-zero exit and the result is not a success
    [ "$code" != 0 ] && [ "$(field operation.outcome <<<"$out")" != succeeded ]
}
refusal_kind() { local r; r=$(field result <<<"$out"); [ "$r" = refused ] || [ "$(field operation.outcome <<<"$out")" = refused ]; }
foreign_list() { local f; f=$(field foreign <<<"$out"); [ -n "$f" ] || f=$(field operation.foreign <<<"$out"); echo "$f"; }

if [ "$MODE" = pre ]; then
    # Nothing of the product is installed on this host (§B paths), checked after every case.
    nothing_installed() { # CASE [skip-unit]
        local p
        for p in "$NODE_BIN" "$INSTANCE" "$H" "$COCKPIT" "$NODE_ENV" /etc/qaspa/operator.json; do
            present "$p" && fail "$1: $p exists on a host where nothing may be installed"
        done
        [ "${2:-}" = skip-unit ] || ! present "$UNIT_FILE" || fail "$1: $UNIT_FILE exists"
        if sudo -n test -d /opt/qaspa/node-bin; then
            [ -z "$(sudo -n find /opt/qaspa/node-bin -mindepth 1 -maxdepth 1 -print -quit)" ] || fail "$1: /opt/qaspa/node-bin is not empty"
        fi
        return 0
    }
    expect_rejected() { # CASE DEST REASON-REGEX
        [ "$code" = 1 ] && [ -n "$reason" ] && grep -Eiq -- "$3" <<<"$reason_core" || fail "$1: expected REJECTED matching /$3/, got $code '$reason' $out"
        ! present "$2" || fail "$1: rejected DEST $2 still exists"
        nothing_installed "$1"
    }
    nothing_installed precondition
    present "$APPDIR" && fail "precondition: $APPDIR already exists; the host is not fresh"
    pass "fresh host: no node-bin, unit, instance record, helper link, Cockpit page, operator.json, node.env or appdir"

    # a) wrong expected seal
    bad_seal=${SEAL%?}$([ "${SEAL: -1}" = 0 ] && echo 1 || echo 0)
    verify wrong-seal "$TAR" "$SCR/dest-wrong-seal" "$bad_seal" "$COMMIT" "$PROFILE"
    expect_rejected wrong-seal "$SCR/dest-wrong-seal" 'trust-anchor|expected seal'
    pass "a) wrong expected seal is REJECTED ($reason); DEST removed, nothing installed"

    # b) one flipped byte in built-cli/kaspa-cli, original artifact-inputs.sha256 kept (seal still matches)
    report=$(tool copy "$TAR" "$SCR/tampered.tar" --flip built-cli/kaspa-cli) || fail "b) fixture: cannot build the tampered tar"
    obs tampered step copy report "$report"
    [ "$(tool seal "$SCR/tampered.tar")" = "$SEAL" ] || fail "b) fixture: tampered tar no longer carries the original seal file"
    verify tampered "$SCR/tampered.tar" "$SCR/dest-tampered" "$SEAL" "$COMMIT" "$PROFILE"
    expect_rejected tampered "$SCR/dest-tampered" '(differ|failed|hash mismatch|checksum)'
    ! grep -Eiq 'trust-anchor|expected seal' <<<"$reason_core" && grep -q 'built-cli/kaspa-cli: FAILED' <<<"$err" \
        || fail "b) tampered: the seal must pass and the hash check must name built-cli/kaspa-cli: $reason / $err"
    rm -f "$SCR/tampered.tar"
    pass "b) a payload byte changed under an unchanged seal is REJECTED by the file hashes ($reason); nothing installed"

    # c) an extra file not listed in artifact-inputs.sha256
    report=$(tool copy "$TAR" "$SCR/extra.tar" --add built-cli/fit-unlisted) || fail "c) fixture: cannot build the extra-file tar"
    obs extra-file step copy report "$report"
    verify extra-file "$SCR/extra.tar" "$SCR/dest-extra" "$SEAL" "$COMMIT" "$PROFILE"
    expect_rejected extra-file "$SCR/dest-extra" 'built-cli/fit-unlisted'
    rm -f "$SCR/extra.tar"
    pass "c) an unlisted extra file is REJECTED by the closed set ($reason); nothing installed"

    # d) wrong profile: operator_profile pq-testnet, re-sealed so the new seal matches
    report=$(tool extract "$TAR" "$SCR/x-profile" && tool set-operator-profile "$SCR/x-profile" pq-testnet) \
        || fail "d) fixture: cannot edit the operator profile"
    obs wrong-profile step edit report "$report"
    mkdir "$SCR/out-profile"
    reseal_out=$(cd "$SCR" && python3 "$BUILD" reseal --dir "$SCR/x-profile" --out "$SCR/out-profile" 2>&1) || fail "d) reseal failed: $reseal_out"
    profile_tar=$(find "$SCR/out-profile" -maxdepth 1 -name '*.tar' -print)
    [ "$(wc -l <<<"$profile_tar")" = 1 ] && [ -f "$profile_tar" ] || fail "d) reseal did not produce exactly one tar: $profile_tar"
    profile_seal=$(tool seal "$profile_tar") || fail "fixture: no seal in the re-sealed tar"
    obs wrong-profile step reseal output "$reseal_out" tar "$profile_tar" seal "$profile_seal"
    verify wrong-profile "$profile_tar" "$SCR/dest-profile" "$profile_seal" "$COMMIT" "$PROFILE"
    expect_rejected wrong-profile "$SCR/dest-profile" 'profile.*pq-testnet'
    pass "d) a re-sealed artifact for operator_profile pq-testnet is REJECTED for profile pq-devnet even with its own seal ($reason)"
    # Control: without the PROFILE argument the same artifact may verify; then the helper itself must refuse it.
    verify wrong-profile-noprofile "$profile_tar" "$SCR/dest-profile-np" "$profile_seal" "$COMMIT"
    if [ "$code" = 0 ]; then
        helper_install wrong-profile-noprofile "$SCR/dest-profile-np" "$profile_seal" "$COMMIT"
        refused || fail "d) helper installed a pq-testnet artifact: $code $out"
        rm_dest "$SCR/dest-profile-np"
        nothing_installed wrong-profile-noprofile
        pass "d) verified without a PROFILE argument, the pq-testnet artifact is still refused by the helper (exit $code); nothing installed"
    else
        expect_rejected wrong-profile-noprofile "$SCR/dest-profile-np" '.'
        pass "d) the pq-testnet artifact is REJECTED by the verifier even without a PROFILE argument ($reason)"
    fi
    sudo -n rm -rf -- "$SCR/x-profile" "$SCR/out-profile"

    # d) consistent foreign chain: genesis.json + manifest chain_id changed, digest recomputed, re-sealed
    report=$(tool extract "$TAR" "$SCR/x-chain" && tool mutate-chain "$SCR/x-chain") || fail "d) fixture: cannot change chain_id"
    obs wrong-chain step mutate report "$report"
    mkdir "$SCR/out-chain"
    reseal_out=$(cd "$SCR" && python3 "$BUILD" reseal --dir "$SCR/x-chain" --out "$SCR/out-chain" 2>&1) || fail "d) chain reseal failed: $reseal_out"
    chain_tar=$(find "$SCR/out-chain" -maxdepth 1 -name '*.tar' -print)
    [ "$(wc -l <<<"$chain_tar")" = 1 ] && [ -f "$chain_tar" ] || fail "d) chain reseal did not produce exactly one tar: $chain_tar"
    chain_seal=$(tool seal "$chain_tar") || fail "fixture: no seal in the re-sealed tar"
    obs wrong-chain step reseal output "$reseal_out" seal "$chain_seal"
    verify wrong-chain "$chain_tar" "$SCR/dest-chain" "$chain_seal" "$COMMIT" "$PROFILE"
    if [ "$code" = 0 ]; then
        helper_install wrong-chain "$SCR/dest-chain" "$chain_seal" "$COMMIT"
        refused || fail "d) helper installed an artifact whose chain_id differs from its compiled identity: $code $out"
        rm_dest "$SCR/dest-chain"
        nothing_installed wrong-chain
        pass "d) a self-consistent artifact with another chain_id verifies, but the helper refuses it against its compiled identity (exit $code)"
    else
        expect_rejected wrong-chain "$SCR/dest-chain" '.'
        pass "d) an artifact with another chain_id is REJECTED by the verifier ($reason); recorded as the rejection point; nothing installed"
    fi
    sudo -n rm -rf -- "$SCR/x-chain" "$SCR/out-chain"

    # The genuine artifact verifies into a read-only DEST (used for e, f, g).
    GEN=$SCR/dest-genuine
    verify genuine "$TAR" "$GEN" "$SEAL" "$COMMIT" "$PROFILE"
    expect_verified genuine "$GEN" "$SEAL" "$COMMIT"
    nothing_installed genuine-verify
    pass "the genuine artifact verifies ($verified_line) into a read-only DEST; verification installs nothing"

    # g) the helper re-checks every file hash: one byte changed in a verified DEST copy
    sudo -n cp -a "$GEN" "$SCR/dest-edited"
    css=$SCR/dest-edited/operator/cockpit/qaspa/qaspa.css
    sudo -n chmod u+w "$css"
    printf '/* fit: edited after verification */\n' | sudo -n tee -a "$css" >/dev/null
    sudo -n chmod a-w "$css"
    helper_install edited-dest "$SCR/dest-edited" "$SEAL" "$COMMIT"
    refused || fail "g) helper installed from a DEST edited after verification: $code $out"
    nothing_installed edited-dest
    rm_dest "$SCR/dest-edited"
    pass "g) a DEST whose Cockpit file changed after verification is refused by the helper's own hash check (exit $code); nothing installed"

    # e) foreign data: an appdir without the ownership marker
    varlib_created=0
    present /var/lib/qaspa || varlib_created=1
    sudo -n install -d -o root -g root -m 0755 /var/lib/qaspa
    sudo -n install -d -o root -g root -m 0750 "$APPDIR"
    sentinel=$APPDIR/fit-foreign-sentinel
    new_id | sudo -n tee "$sentinel" >/dev/null
    sentinel_sha=$(rsha "$sentinel")
    listing=$(sudo -n ls -A "$APPDIR")
    remove_foreign_data() {
        if [ "$(rsha "$sentinel" 2>/dev/null)" = "$sentinel_sha" ] && [ "$(sudo -n ls -A "$APPDIR")" = fit-foreign-sentinel ]; then
            sudo -n rm -f -- "$sentinel" && sudo -n rmdir -- "$APPDIR"
            if [ "$varlib_created" = 1 ]; then sudo -n rmdir -- /var/lib/qaspa; fi
        else
            log "foreign data fixture changed; left in place for inspection"
        fi
    }
    CLEANUPS+=(remove_foreign_data)
    helper_install foreign-data "$GEN" "$SEAL" "$COMMIT" --op-id "$(new_id)"
    foreign=$(foreign_list)
    [ "$code" = 3 ] && refusal_kind && grep -q -- "$APPDIR" <<<"$foreign" || fail "e) install over foreign data: $code $out"
    [ "$(rsha "$sentinel")" = "$sentinel_sha" ] && [ "$(sudo -n ls -A "$APPDIR")" = "$listing" ] \
        || fail "e) the foreign appdir was modified"
    nothing_installed foreign-data
    obs foreign-data step after sentinel_sha "$sentinel_sha" listing "$listing" foreign "$foreign"
    remove_foreign_data
    unset 'CLEANUPS[${#CLEANUPS[@]}-1]'
    present "$APPDIR" && fail "e) foreign data fixture could not be removed"
    pass "e) install over an appdir without the marker is refused (exit 3, foreign $foreign); sentinel intact; fixture removed"

    # f) foreign unit: qaspa-node.service without the ownership marker
    printf '# fit fixture: a foreign unit without the qaspa-operator ownership marker\n[Service]\nType=oneshot\nExecStart=/bin/true\n' \
        | sudo -n tee "$UNIT_FILE" >/dev/null
    sudo -n systemctl daemon-reload
    unit_sha=$(rsha "$UNIT_FILE")
    remove_foreign_unit() {
        if [ "$(rsha "$UNIT_FILE" 2>/dev/null)" = "$unit_sha" ]; then
            sudo -n rm -f -- "$UNIT_FILE"
            sudo -n systemctl daemon-reload
        else
            log "foreign unit fixture changed; left in place for inspection"
        fi
    }
    CLEANUPS+=(remove_foreign_unit)
    helper_install foreign-unit "$GEN" "$SEAL" "$COMMIT" --op-id "$(new_id)"
    foreign=$(foreign_list)
    [ "$code" = 3 ] && refusal_kind && grep -Eq -- "$UNIT_FILE|$UNIT" <<<"$foreign" || fail "f) install over a foreign unit: $code $out"
    [ "$(rsha "$UNIT_FILE")" = "$unit_sha" ] && [ "$(active)" = inactive ] && [ -z "$(inv)" ] \
        && [ "$(systemctl is-enabled "$UNIT" 2>/dev/null || true)" != enabled ] || fail "f) the foreign unit was modified, enabled or started"
    nothing_installed foreign-unit skip-unit
    present "$APPDIR" && fail "f) install created $APPDIR while refusing"
    remove_foreign_unit
    unset 'CLEANUPS[${#CLEANUPS[@]}-1]'
    present "$UNIT_FILE" && fail "f) foreign unit fixture could not be removed"
    pass "f) install over a unit without the ownership marker is refused (exit 3, foreign $foreign); unit untouched, not started; fixture removed"

    rm_dest "$GEN"
    nothing_installed final
    pass "pre-install artifact checks complete; host left without any product path or fixture"
    exit 0
fi

# ------------------------------------------------------------------------------------------------
# post: the owned instance installed by the bootstrap is running.
status_json() { "$H" status; }
wait_identity() { # CASE
    local i s
    for i in $(seq 1 180); do
        s=$(status_json) || true
        if [ "$(field chain.status <<<"$s")" = ok ] && [ "$(field chain.identity.match <<<"$s")" = true ]; then
            status=$s
            return 0
        fi
        sleep 1
    done
    fail "$1: node RPC identity did not match within 180s: $s"
}
fingerprint() { # stable host state of the owned instance, one key=value per line
    echo "instance_sha=$(rsha "$INSTANCE")"
    echo "instance_id=$(sudo -n cat "$INSTANCE" | field id)"
    echo "instance_commit=$(sudo -n cat "$INSTANCE" | field artifact.commit)"
    echo "link=$(readlink /usr/local/bin/qaspa-operator)"
    echo "unit_sha=$(rsha "$UNIT_FILE")"
    echo "env_sha=$(rsha "$NODE_ENV")"
    echo "env_prev_sha=$(if present "$NODE_ENV_PREV"; then rsha "$NODE_ENV_PREV"; else echo absent; fi)"
    echo "appdir_inode=$(sudo -n stat -c %i "$APPDIR")"
    echo "marker=$(sudo -n cat "$APPDIR/.qaspa-instance")"
    echo "node_bins=$(sudo -n ls -1 /opt/qaspa/node-bin | tr '\n' ' ')"
    echo "cockpit=$(sudo -n find "$COCKPIT" -type f -exec sha256sum {} + | sort | sha256sum | cut -c1-64)"
    echo "invocation=$(inv)"
    echo "active=$(active)"
}
fp() { sed -n "s/^$1=//p" <<<"$2"; }
same_except() { # LABEL BEFORE AFTER KEY...: fail if any key other than the listed ones differs
    local label=$1 before=$2 after=$3
    shift 3
    local diffs
    diffs=$(diff <(grep -v -E "^($(IFS='|'; echo "${*:-^}"))=" <<<"$before") <(grep -v -E "^($(IFS='|'; echo "${*:-^}"))=" <<<"$after") || true)
    [ -z "$diffs" ] || fail "$label changed the owned instance: $diffs"
}

wait_identity precondition
fp0=$(fingerprint)
id=$(fp instance_id "$fp0")
[ -n "$id" ] && [ "$(fp marker "$fp0")" = "$id" ] && sudo -n grep -qx "# qaspa-operator: owned instance $id" "$UNIT_FILE" \
    && [ "$(fp instance_commit "$fp0")" = "$COMMIT" ] && [ "$(fp active "$fp0")" = active ] \
    && [ "$(fp link "$fp0")" = "$NODE_BIN/qaspa-operator" ] || fail "precondition: not a running package-owned instance of $COMMIT: $fp0"
obs precondition fingerprint "$fp0"
pass "package-owned instance $id of $COMMIT: instance.json, appdir marker and unit marker agree; unit active"

# A non-default saved and applied setting that a reinstall must keep.
rev=$("$H" config show | field revision)
set +e
out=$(sudo -n "$H" config set maxinpeers=17 --base-revision "$rev" --restart --op-id "$(new_id)" 2>>"$EVIDENCE/artifact-checks.stderr")
code=$?
set -e
obs non-default-setting exit "$code" result "$(tail -n 1 <<<"$out")"
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "config set maxinpeers=17: $code $out"
wait_identity non-default-setting
pass "non-default setting maxinpeers=17 saved and applied before the reinstall"

reinstall() { # CASE: verify the same tar into a new DEST and run the bootstrap install from it
    local dest=$SCR/dest-$1
    verify "$1" "$TAR" "$dest" "$SEAL" "$COMMIT" "$PROFILE"
    expect_verified "$1" "$dest" "$SEAL" "$COMMIT"
    helper_install "$1" "$dest" "$SEAL" "$COMMIT" --op-id "$(new_id)"
    last_dest=$dest
}

# Reinstall of the same commit on the running owned instance keeps data, settings and the running process.
wait_identity reinstall-running
daa0=$(field chain.virtual_daa_score <<<"$status")
fp1=$(fingerprint)
reinstall reinstall-running
inst_out=$out
[ "$code" = 0 ] && [ "$(field operation.state <<<"$out")" = final ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] \
    && [ "$(field operation.action <<<"$out")" = install ] && [ "$(field operation.params.commit <<<"$out")" = "$COMMIT" ] \
    && grep -Eiq '(existing|already|reinstall)' <<<"$(field operation.message <<<"$out")" || fail "reinstall of the same commit: $code $out"
fp2=$(fingerprint)
same_except "reinstall of a running instance" "$fp1" "$fp2" instance_sha
wait_identity reinstall-running-after
daa1=$(field chain.virtual_daa_score <<<"$status")
[ "$daa1" -ge "$daa0" ] || fail "virtual DAA score went back after reinstall: $daa0 -> $daa1"
obs reinstall-running before "$fp1" after "$fp2" daa_before "$daa0" daa_after "$daa1" message "$(field operation.message <<<"$inst_out")"
pass "same-commit reinstall: succeeded ('$(field operation.message <<<"$inst_out")'); same appdir inode/marker/id, node.env and unit bytes, invocation $(fp invocation "$fp2") kept, DAA $daa0 -> $daa1, identity matches"

# Installed files equal the sealed hashes of the artifact.
sums=$last_dest/artifact-inputs.sha256
[ "$(sha256sum < "$sums" | cut -c1-64)" = "$SEAL" ] || fail "DEST seal file does not hash to the expected seal"
for b in kaspad kaspa-cli qaspa-operator; do
    want=$(awk -v p="built-cli/$b" '$2 == p { print $1 }' "$sums")
    got=$(sudo -n sha256sum "$NODE_BIN/$b" | cut -c1-64)
    [ -n "$want" ] && [ "$want" = "$got" ] || fail "$NODE_BIN/$b sha256 $got differs from sealed $want"
done
sealed_cockpit=$(awk '$2 ~ /^operator\/cockpit\/qaspa\// { sub(/^operator\/cockpit\/qaspa\//, "", $2); print $1 "  " $2 }' "$sums" | sort -k2)
installed_cockpit=$(cd "$COCKPIT" && sudo -n find . -type f -printf '%P\n' | while read -r f; do echo "$(sudo -n sha256sum "$f" | cut -c1-64)  $f"; done | sort -k2)
[ -n "$sealed_cockpit" ] && [ "$sealed_cockpit" = "$installed_cockpit" ] || fail "Cockpit files differ from the sealed set: $installed_cockpit"
obs sealed-hashes node_bin "$(sudo -n sha256sum "$NODE_BIN"/kaspad "$NODE_BIN"/kaspa-cli "$NODE_BIN"/qaspa-operator)" cockpit "$installed_cockpit"
rm_dest "$last_dest"
pass "installed node-bin binaries and the Cockpit package (closed set) equal the sealed artifact hashes"

# A stopped unit stays stopped across a reinstall.
set +e
out=$(sudo -n "$H" act stop 2>>"$EVIDENCE/artifact-checks.stderr")
code=$?
set -e
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(active)" != active ] || fail "act stop: $code $out"
fp3=$(fingerprint)
reinstall reinstall-stopped
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "reinstall of a stopped instance: $code $out"
fp4=$(fingerprint)
same_except "reinstall of a stopped instance" "$fp3" "$fp4" instance_sha
[ "$(active)" != active ] && [ "$(systemctl show "$UNIT" -p MainPID --value)" = 0 ] || fail "reinstall started a stopped unit"
obs reinstall-stopped before "$fp3" after "$fp4"
rm_dest "$last_dest"
set +e
out=$(sudo -n "$H" act start 2>>"$EVIDENCE/artifact-checks.stderr")
code=$?
set -e
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] && [ "$(active)" = active ] || fail "act start: $code $out"
wait_identity restarted
pass "a stopped unit stays stopped across a same-commit reinstall ($(fp active "$fp4")); act start brings it back with identity match"

# A different commit on the owned instance is refused ("use update"): the same payload presented as another commit.
fake=${COMMIT%?}$([ "${COMMIT: -1}" = 0 ] && echo 1 || echo 0)
report=$(tool extract "$TAR" "$SCR/x-commit" && tool fake-commit "$SCR/x-commit" "$COMMIT" "$fake") \
    || fail "different-commit fixture: cannot rewrite the source commit"
obs different-commit step edit report "$report"
mkdir "$SCR/out-commit"
reseal_out=$(cd "$SCR" && python3 "$BUILD" reseal --dir "$SCR/x-commit" --out "$SCR/out-commit" 2>&1) || fail "different-commit reseal failed: $reseal_out"
commit_tar=$(find "$SCR/out-commit" -maxdepth 1 -name '*.tar' -print)
[ "$(wc -l <<<"$commit_tar")" = 1 ] && [ -f "$commit_tar" ] || fail "different-commit reseal did not produce exactly one tar"
commit_seal=$(tool seal "$commit_tar") || fail "fixture: no seal in the re-sealed tar"
obs different-commit step reseal output "$reseal_out" seal "$commit_seal" fake_commit "$fake"
verify different-commit "$commit_tar" "$SCR/dest-commit" "$commit_seal" "$fake" "$PROFILE"
expect_verified different-commit "$SCR/dest-commit" "$commit_seal" "$fake"
fp5=$(fingerprint)
helper_install different-commit "$SCR/dest-commit" "$commit_seal" "$fake" --op-id "$(new_id)"
[ "$code" = 3 ] && refusal_kind && grep -qi update <<<"$out" || fail "different commit on the owned instance: $code $out"
fp6=$(fingerprint)
same_except "refused different-commit install" "$fp5" "$fp6"
! present "/opt/qaspa/node-bin/$fake" || fail "refused install created /opt/qaspa/node-bin/$fake"
rm_dest "$SCR/dest-commit"
sudo -n rm -rf -- "$SCR/x-commit" "$SCR/out-commit"
pass "install of a verified artifact of another commit on the owned instance is refused (exit 3, 'use update'); nothing changed"

# The helper checks --expect-commit and --expect-seal against the DEST it installs from.
GEN=$SCR/dest-mismatch
verify mismatch "$TAR" "$GEN" "$SEAL" "$COMMIT" "$PROFILE"
expect_verified mismatch "$GEN" "$SEAL" "$COMMIT"
fp7=$(fingerprint)
helper_install expect-commit-mismatch "$GEN" "$SEAL" "$fake"
refused || fail "install with --expect-commit not matching the DEST: $code $out"
bad_seal=${SEAL%?}$([ "${SEAL: -1}" = 0 ] && echo 1 || echo 0)
helper_install expect-seal-mismatch "$GEN" "$bad_seal" "$COMMIT"
refused || fail "install with --expect-seal not matching the DEST: $code $out"
same_except "refused mismatched installs" "$fp7" "$(fingerprint)"
rm_dest "$GEN"
pass "the helper refuses a DEST whose commit or seal differs from --expect-commit/--expect-seal; nothing changed"

# Restore the default setting (applied) so later steps see defaults.
rev=$("$H" config show | field revision)
set +e
out=$(sudo -n "$H" config set maxinpeers=16 --base-revision "$rev" --restart --op-id "$(new_id)" 2>>"$EVIDENCE/artifact-checks.stderr")
code=$?
set -e
[ "$code" = 0 ] && [ "$(field operation.outcome <<<"$out")" = succeeded ] || fail "restore maxinpeers=16: $code $out"
wait_identity final
[ "$(fp instance_id "$(fingerprint)")" = "$id" ] || fail "instance id changed"
pass "post-install artifact checks complete; maxinpeers restored to 16, instance $id running"
