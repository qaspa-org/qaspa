#!/usr/bin/env python3
"""Drives one real `kaspa-cli` process through a pseudo-terminal (the CLI needs a TTY).

usage: cli_session.py <kaspa-cli> <home> <password> <script.json>

script.json is a list of [command, expect_regex]. Each command is typed at the `$ ` prompt; password prompts are
answered with <password>; the session waits until the output after the command matches expect_regex (or an
`ERROR`/`Error` line appears), then goes on. The transcript of each command is printed as one JSON line:
{"command": ..., "output": ..., "ok": bool}. The session ends with `exit`. Exit status 0 requires every expectation and a reaped CLI exit 0; cleanup after a timeout remains failure.
Used by run.sh inside a linux/amd64 container: compact PQ signing is Linux x86_64 only.
"""
import json
import os
from pathlib import Path
import pty
import re
import select
import signal
import sys
import time

ANSI = re.compile(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b[()][0-9A-Za-z]|\r")
PASSWORD = re.compile(r"(?:Enter|Re-enter) wallet password:")
# PQ root wallet E2E (root wallet plan A9): with QASPA_E2E_WORDS_FILE set, 24 printed recovery words are kept in that
# file (disposable test roots only) and answer the hidden recovery-words prompt; they never reach the transcript
WORDS_PROMPT = re.compile(r"Enter the 24 recovery words:")
WORD_LINE = re.compile(r"^(\s*\d{1,2}\.) [a-z]+$", re.M)
WORDS_FILE = os.environ.get("QASPA_E2E_WORDS_FILE")


def capture_words(text):
    words = re.findall(r"^\s*\d{1,2}\. ([a-z]+)$", text, re.M)
    if WORDS_FILE and len(words) == 24:
        with open(WORDS_FILE, "w") as f:
            f.write(" ".join(words))


def redact_words(text):
    return WORD_LINE.sub(r"\1 <redacted>", text)


def run_session(cli, home, password, script_path):
    """Run one owned child and report command, exit and cleanup evidence without accepting a failed exit."""
    script = json.load(open(script_path))
    os.makedirs(home, exist_ok=True)
    pid, fd = pty.fork()
    if pid == 0:
        os.environ["HOME"] = home
        os.environ["TERM"] = "dumb"
        os.execv(cli, [cli])
    buf = ""
    dead = False
    child_status = None
    child_owned = True
    cleanup_signals = []

    def read(timeout):
        nonlocal buf, dead
        r, _, _ = select.select([fd], [], [], timeout)
        if r:
            try:
                data = os.read(fd, 65536).decode(errors="replace")
            except OSError:  # the CLI exited or was killed
                dead = True
                return False
            if not data:
                dead = True
                return False
            buf += ANSI.sub("", data)
            return True
        return False

    def send(text):
        try:
            os.write(fd, text.encode())
            time.sleep(0.1)
            os.write(fd, b"\r")
        except OSError:
            pass

    def after_echo(start):
        """Output after the echoed command line: an expectation never matches the typed text itself."""
        tail = buf[start:]
        return tail.split("\n", 1)[1] if "\n" in tail else ""

    def wait_for(pattern, timeout, start=0):
        """Waits for `pattern` after the echoed command, answering each password prompt once (the status line may
        redraw after a prompt, so prompts are counted, not matched at the end of the buffer)."""
        answered = words_answered = 0
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline and not dead:
            if len(PASSWORD.findall(buf[start:])) > answered:
                answered += 1
                send(password)
                continue
            if WORDS_FILE and len(WORDS_PROMPT.findall(buf[start:])) > words_answered:
                words_answered += 1
                send(open(WORDS_FILE).read().strip())
                continue
            if re.search(pattern, after_echo(start), re.M):
                return True, start
            read(0.2)
        return False, start

    def poll_child():
        nonlocal child_status, child_owned
        if not child_owned:
            return child_status is not None
        try:
            done, status = os.waitpid(pid, os.WNOHANG)
        except ChildProcessError:
            # Exit evidence is unavailable; never signal a possibly reused numeric PID.
            child_owned = False
            raise RuntimeError("CLI child exit status is unavailable")
        if done:
            child_status = status
            child_owned = False
            return True
        return False

    def wait_child(timeout):
        deadline = time.monotonic() + timeout
        while True:
            # Always reap, including when the PTY keeps producing output.
            if poll_child():
                return True
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                return False
            delay = min(0.1, remaining)
            if dead:
                # PTY EOF does not establish process exit.
                time.sleep(delay)
            else:
                read(delay)

    def terminate_child():
        if poll_child():
            return
        for sig, timeout in ((signal.SIGTERM, 2.0), (signal.SIGKILL, 2.0)):
            # An unreaped direct child still owns this PID. Do not target a process group.
            try:
                os.kill(pid, sig)
                cleanup_signals.append(int(sig))
            except ProcessLookupError:
                pass
            if wait_child(timeout):
                return
        raise RuntimeError("CLI child did not exit and could not be reaped")

    ok_all = False
    graceful_exit = False
    try:
        native = os.environ.get("QASPA_E2E_NATIVE_WORK")
        if native:
            (Path(native) / "cli.pid").write_text(str(pid))
        ready, _ = wait_for(r"\$ ?$", 60)
        ok_all = ready and not dead
        if ok_all:
            end = time.monotonic() + 2.0  # settle raw mode and banner before the first keystroke
            while time.monotonic() < end:
                read(0.2)
            for command, expect in script:
                start = len(buf)
                send(command.replace("/work/", native + "/") if native else command)
                ok, _ = wait_for(rf"(?:{expect})|^(?:ERROR|Error)\b", 240, start)
                # Let trailing output and the next prompt arrive.
                end = time.monotonic() + 1.0
                while time.monotonic() < end:
                    read(0.2)
                output = buf[start:]
                capture_words(output)
                output = redact_words(output)
                matched = ok and re.search(expect, after_echo(start), re.M) is not None
                ok_all &= matched
                print(json.dumps({"command": command if password not in command else "<redacted>",
                                  "output": output.strip(), "ok": matched}), flush=True)
                if not matched or dead:
                    ok_all &= not dead
                    break
        else:
            print("CLI initial prompt did not become ready", file=sys.stderr)
        if not dead:
            send("exit")
        graceful_exit = wait_child(10.0)
        if not graceful_exit:
            print("CLI did not exit within 10 seconds", file=sys.stderr)
    finally:
        try:
            if child_owned:
                terminate_child()
        finally:
            os.close(fd)
            if native:
                (Path(native) / "cli.pid").unlink(missing_ok=True)

    clean_exit = (graceful_exit and child_status is not None
                  and os.WIFEXITED(child_status) and os.WEXITSTATUS(child_status) == 0)
    if not clean_exit and child_status is not None:
        print(f"CLI exit status: {os.waitstatus_to_exitcode(child_status)}", file=sys.stderr)
    return {
        "expectations_complete": bool(ok_all),
        "clean_exit": clean_exit,
        "reaped": child_status is not None,
        "exit_status": os.waitstatus_to_exitcode(child_status) if child_status is not None else None,
        "shutdown_timed_out": not graceful_exit,
        "cleanup_signals": cleanup_signals,
    }


def main():
    outcome = run_session(*sys.argv[1:5])
    sys.exit(0 if outcome["expectations_complete"] and outcome["clean_exit"] else 1)


if __name__ == "__main__":
    main()
