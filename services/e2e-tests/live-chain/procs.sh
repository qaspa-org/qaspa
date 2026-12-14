# Process ownership for the live-chain runners (run.sh, integrated.sh, browser.sh): every long-running process is
# started by spawn as the leader of its own process group, and cleanup signals only those recorded groups. A launcher's
# descendants (react-router-serve's server, a subshell's exec) stay in the group even after the launcher exits; a
# process that merely listens on one of the run's ports afterwards is never signalled.

# spawn command...: runs it in the background as the leader of a new process group (job control on for this fork
# only; stdin from /dev/null as for any asynchronous command without job control). $! is its pid and process group id.
spawn() {
    set -m
    "$@" </dev/null &
    set +m
}

# in_dir dir command...: for spawn, runs the command in that directory (the background subshell changes directory and
# execs, so the recorded pid is the command itself)
in_dir() { cd "$1" && shift && exec "$@"; }

# pids_alive pid...: succeeds while one of those processes, or a member of the process group it leads, has not exited
# (a zombie counts as exited)
pids_alive() {
    ps -A -o pid=,pgid=,stat= 2>/dev/null | awk -v want=" $* " '
        $3 !~ /^Z/ && (index(want, " " $1 " ") || index(want, " " $2 " ")) { found = 1 }
        END { exit !found }'
}

# stop_pids pid...: TERM to each recorded process and the group it leads, at most 15s for all of them and their group
# members to exit, then KILL; signals only those processes and groups, never waits unbounded on one that ignores TERM
stop_pids() {
    local p
    for p in "$@"; do kill -TERM -- "-$p" 2>/dev/null || true; kill -TERM "$p" 2>/dev/null || true; done
    for _ in $(seq 30); do
        pids_alive "$@" || break
        sleep 0.5
    done
    for p in "$@"; do
        kill -KILL -- "-$p" 2>/dev/null || true; kill -KILL "$p" 2>/dev/null || true
        wait "$p" 2>/dev/null || true
    done
}
