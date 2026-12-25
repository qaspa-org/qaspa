# Process ownership for the live-chain runners (run.sh, integrated.sh, browser.sh): every long-running process is
# started by spawn as the leader of its own process group, and cleanup signals only those recorded groups, and only
# the group (kill -- -pgid), never a bare pid. A launcher's descendants (react-router-serve's server, a subshell's
# exec) stay in the group even after the launcher exits; a process that merely listens on one of the run's ports
# afterwards is never signalled.
#
# An ownership record, taken at spawn, is the leader's pid (= its process group id), the leader's start time and an
# owner token unique to this spawn, exported to the leader as LIVE_CHAIN_OWNER and so inherited by its descendants.
# Right before every signal, group_verdict looks for positive evidence that the recorded group still holds a process
# of ours:
#   leader   the leader runs with the recorded start time (its pid has not been reused);
#   members  the leader is gone (kill -0: no such process) and a live member of the group carries the owner token.
#            Group ids are not reused while any member lives, so that member's group is the original one; a group a
#            new, unrelated leader created with a reused id carries no token of ours (it ran after ours was gone).
# Otherwise there is no signal:
#   none     the leader is gone and the group has no live member;
#   reused   a live process holds the pid with another start time (so the original group is gone too: a pid is not
#            handed out while a group of that id exists);
#   foreign  the leader is gone and every live member of that group id is readable and not ours;
#   unknown  the leader's or a member's identity cannot be read (or the leader reappeared mid-check): a message names
#            the group, the record is kept, and nothing is signalled. The token is read from /proc/<pid>/environ, so
#            outside Linux a group whose leader has exited is always unknown: left for a human, never guessed at.
# none, reused and foreign retire the record (removed from pids), so a later cleanup never signals that number again.
#
# Residual race: kill(2) on a process group cannot be bound to the observation before it. If, between the last
# verdict and the signal (a few microseconds, one fork-free builtin), the whole group exits and its id is then handed
# to a new group leader, that group receives the signal. That needs the kernel to wrap the pid space within that
# window; no portable shell primitive (pidfd) closes it.

owner_nonce=${owner_nonce:-$$.$RANDOM$RANDOM.$(date +%s)}
owner_seq=${owner_seq:-0}

# start_of pid: the process's start time (Linux: /proc/<pid>/stat field 22, clock ticks since boot; elsewhere ps lstart,
# whole seconds, with the parent pid to tell apart two processes started in the same second); fails if it is gone or
# unreadable
start_of() {
    local s
    if [ -r /proc/self/stat ]; then
        s=$(cat "/proc/$1/stat" 2>/dev/null) || return 1
        s=${s##*) }   # field 2 (comm) may hold spaces; the rest starts at field 3
        # shellcheck disable=SC2086
        set -- $s
        [ -n "${20:-}" ] || return 1
        echo "${20}"
    else
        s=$(ps -o lstart=,ppid= -p "$1" 2>/dev/null) && [ -n "$s" ] && echo "$s"
    fi
}

# pid_state pid: "exists" (kill -0 succeeds, or is refused for permission), "gone" (no such process), else "unknown"
pid_state() {
    local err
    if err=$(LC_ALL=C builtin kill -0 "$1" 2>&1); then echo exists
    else
        case $err in
            *"No such process"*) echo gone ;;
            *"not permitted"*) echo exists ;;
            *) echo unknown ;;
        esac
    fi
}

# group_members pgid: the live (non-zombie) processes whose group id is pgid, one pid per line; fails if the process
# list cannot be read
group_members() {
    local list
    list=$(ps -A -o pid=,pgid=,stat= 2>/dev/null) && [ -n "$list" ] || return 1
    awk -v g="$1" '$2 == g && $3 !~ /^Z/ { print $1 }' <<<"$list"
}

# owner_of pid: the process's LIVE_CHAIN_OWNER (empty if it has none); fails if its environment cannot be read
owner_of() {
    local env
    [ -r /proc/self/environ ] || return 1
    env=$(tr '\0' '\n' <"/proc/$1/environ" 2>/dev/null) || return 1
    [ -n "$env" ] || return 1   # a zombie's or a kernel thread's environment is empty: unreadable, not "not ours"
    sed -n 's/^LIVE_CHAIN_OWNER=//p' <<<"$env" | head -n 1
}

# pids_alive pid...: succeeds while one of those processes, or a member of the process group it leads, has not exited
# (a zombie counts as exited). Used only to wait and to decide retirement, never to decide a signal.
pids_alive() {
    ps -A -o pid=,pgid=,stat= 2>/dev/null | awk -v want=" $* " '
        $3 !~ /^Z/ && (index(want, " " $1 " ") || index(want, " " $2 " ")) { found = 1 }
        END { exit !found }'
}

# spawn command...: runs it in the background as the leader of a new process group (job control on for this fork
# only; stdin from /dev/null as for any asynchronous command without job control), with LIVE_CHAIN_OWNER set to a
# token unique to this spawn. $! is its pid and process group id; its start time and the token are the ownership record.
spawn() {
    local token
    owner_seq=$((owner_seq + 1))
    token=$owner_nonce.$owner_seq
    set -m
    LIVE_CHAIN_OWNER=$token "$@" </dev/null &
    set +m
    printf -v "owned_start_$!" '%s' "$(start_of $! || true)"
    printf -v "owned_token_$!" '%s' "$token"
}

# in_dir dir command...: for spawn, runs the command in that directory (the background subshell changes directory and
# execs, so the recorded pid is the command itself)
in_dir() { cd "$1" && shift && exec "$@"; }

# group_verdict pid: leader, members, none, reused, foreign or unknown for that record (see the top of this file);
# "untracked" if spawn did not record it or it was retired
group_verdict() {
    local p=$1 rec=owned_start_$1 tok=owned_token_$1 now state members m o mine=0 unreadable=0
    [ -n "${!rec+x}" ] || { echo untracked; return; }
    if now=$(start_of "$p"); then
        if [ -n "${!rec}" ] && [ "$now" = "${!rec}" ]; then echo leader
        elif [ -n "${!rec}" ]; then echo reused
        else echo unknown   # no start time was recorded at spawn: nothing to compare with
        fi
        return
    fi
    state=$(pid_state "$p")
    [ "$state" = gone ] || { echo unknown; return; }   # exists but unreadable, or the check itself failed
    members=$(group_members "$p") || { echo unknown; return; }
    [ -n "$members" ] || { echo none; return; }
    for m in $members; do
        [ "$m" = "$p" ] && { echo unknown; return; }   # the pid came back between the two checks
        if o=$(owner_of "$m"); then
            [ -n "${!tok-}" ] && [ "$o" = "${!tok}" ] && mine=1
        else
            unreadable=1
        fi
    done
    if [ $mine = 1 ]; then echo members
    elif [ $unreadable = 1 ]; then echo unknown
    else echo foreign
    fi
}

# signal_owned sig pid: signals the recorded group only on positive evidence that it is still ours (re-checked now);
# retires the record when that evidence shows the group gone or not ours; a failed group signal is reported, never
# retried on the bare pid. Succeeds when the group was signalled.
signal_owned() {
    local v
    v=$(group_verdict "$2")
    case $v in
        leader|members)
            kill -"$1" -- "-$2" 2>/dev/null && return 0
            echo "procs.sh: SIG$1 to process group $2 failed; not retried on the pid" >&2 ;;
        none) wait "$2" 2>/dev/null || true; retire "$2" ;;
        reused|foreign|untracked) retire "$2" ;;
        *) echo "procs.sh: process group $2 cannot be verified as this run's (identity unreadable); not signalled," \
               "left for manual cleanup" >&2 ;;
    esac
    return 1
}

# retire pid...: drops the ownership records: removed from pids, never signalled again
retire() {
    local q p keep=()
    for q in ${pids[@]+"${pids[@]}"}; do
        for p in "$@"; do [ "$q" = "$p" ] && continue 2; done
        keep+=("$q")
    done
    pids=(${keep[@]+"${keep[@]}"})
    for p in "$@"; do unset "owned_start_$p" "owned_token_$p"; done
}

# reap pid...: after a process was stopped, collects its status and retires each record whose group has no live member
reap() {
    local p
    for p in "$@"; do wait "$p" 2>/dev/null || true; done
    for p in "$@"; do pids_alive "$p" || retire "$p"; done
}

# stop_pids pid...: TERM to each recorded group still verifiably ours, at most 15s for them to exit, then KILL to those
# still verifiably ours (the verdict is taken again right before each signal). Records shown gone or not ours are
# retired without a signal; an unverifiable record is reported and kept, never signalled; every group confirmed gone
# is retired. Never waits unbounded on a process that ignores TERM.
stop_pids() {
    local p live=()
    for p in "$@"; do signal_owned TERM "$p" && live+=("$p"); done
    [ ${#live[@]} -gt 0 ] || return 0
    for _ in $(seq 30); do
        pids_alive "${live[@]}" || break
        sleep 0.5
    done
    for p in "${live[@]}"; do pids_alive "$p" && { signal_owned KILL "$p" || true; }; done
    reap "${live[@]}"
}
