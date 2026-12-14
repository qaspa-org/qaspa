# Process ownership for the live-chain runners (run.sh, integrated.sh, browser.sh): every long-running process is
# started by spawn as the leader of its own process group, and cleanup signals only those recorded groups. A launcher's
# descendants (react-router-serve's server, a subshell's exec) stay in the group even after the launcher exits; a
# process that merely listens on one of the run's ports afterwards is never signalled.
#
# An ownership record is the leader's pid (= its process group id) with the leader's start time, taken at spawn. It is
# retired (removed from pids) once the group is confirmed gone, so a later cleanup never signals that number again.
# While a record is held, a live process with that pid but another start time is not ours and is never signalled.

# start_of pid: the process's start time (Linux: /proc/<pid>/stat field 22, clock ticks since boot; elsewhere ps lstart,
# whole seconds, with the parent pid to tell apart two processes started in the same second); fails if it is gone
start_of() {
    local s
    if [ -r /proc/self/stat ]; then
        s=$(cat "/proc/$1/stat" 2>/dev/null) || return 1
        s=${s##*) }   # field 2 (comm) may hold spaces; the rest starts at field 3
        # shellcheck disable=SC2086
        set -- $s
        echo "${20}"
    else
        s=$(ps -o lstart=,ppid= -p "$1" 2>/dev/null) && [ -n "$s" ] && echo "$s"
    fi
}

# spawn command...: runs it in the background as the leader of a new process group (job control on for this fork
# only; stdin from /dev/null as for any asynchronous command without job control). $! is its pid and process group id;
# its start time is recorded as the ownership record.
spawn() {
    set -m
    "$@" </dev/null &
    set +m
    printf -v "owned_start_$!" '%s' "$(start_of $! || true)"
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

# owned pid: spawn recorded it and it has not been retired; a live process with that pid must have the recorded start
# time (a leader that has exited leaves its group id reserved while members remain, so that group is still ours)
owned() {
    local var=owned_start_$1 now
    [ -n "${!var+x}" ] || return 1
    now=$(start_of "$1") || return 0
    [ -n "${!var}" ] && [ "$now" = "${!var}" ]
}

# retire pid...: drops the ownership records: removed from pids, never signalled again
retire() {
    local q p keep=()
    for q in ${pids[@]+"${pids[@]}"}; do
        for p in "$@"; do [ "$q" = "$p" ] && continue 2; done
        keep+=("$q")
    done
    pids=(${keep[@]+"${keep[@]}"})
    for p in "$@"; do unset "owned_start_$p"; done
}

# reap pid...: after a process was stopped, collects its status and retires each record whose group has no live member
reap() {
    local p
    for p in "$@"; do wait "$p" 2>/dev/null || true; done
    for p in "$@"; do pids_alive "$p" || retire "$p"; done
}

# stop_pids pid...: for each owned record with a live group member: TERM to the group, at most 15s for all of them to
# exit, then KILL to the groups still alive and still owned. A record with no live member, or whose pid now names
# another process, is retired without a signal; every group confirmed gone is retired. Never waits unbounded on a
# process that ignores TERM.
stop_pids() {
    local p live=()
    for p in "$@"; do
        if ! owned "$p"; then retire "$p"
        elif pids_alive "$p"; then live+=("$p")
        else reap "$p"
        fi
    done
    [ ${#live[@]} -gt 0 ] || return 0
    for p in "${live[@]}"; do kill -TERM -- "-$p" 2>/dev/null || kill -TERM "$p" 2>/dev/null || true; done
    for _ in $(seq 30); do
        pids_alive "${live[@]}" || break
        sleep 0.5
    done
    for p in "${live[@]}"; do
        if pids_alive "$p" && owned "$p"; then kill -KILL -- "-$p" 2>/dev/null || kill -KILL "$p" 2>/dev/null || true; fi
    done
    reap "${live[@]}"
}
