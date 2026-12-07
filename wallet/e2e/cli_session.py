#!/usr/bin/env python3
"""Drives one real `kaspa-cli` process through a pseudo-terminal (the CLI needs a TTY).

usage: cli_session.py <kaspa-cli> <home> <password> <script.json>

script.json is a list of [command, expect_regex]. Each command is typed at the `$ ` prompt; password prompts are
answered with <password>; the session waits until the output after the command matches expect_regex (or an
`ERROR`/`Error` line appears), then goes on. The transcript of each command is printed as one JSON line:
{"command": ..., "output": ..., "ok": bool}. The session ends with `exit`. Exit status 0 iff every expectation matched.
Used by run.sh inside a linux/amd64 container: compact PQ signing is Linux x86_64 only.
"""
import json
import os
import pty
import re
import select
import sys
import time

ANSI = re.compile(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b[()][0-9A-Za-z]|\r")
PASSWORD = re.compile(r"(?:Enter|Re-enter) wallet password:")


def main():
    cli, home, password, script_path = sys.argv[1:5]
    script = json.load(open(script_path))
    os.makedirs(home, exist_ok=True)
    pid, fd = pty.fork()
    if pid == 0:
        os.environ["HOME"] = home
        os.environ["TERM"] = "dumb"
        os.execv(cli, [cli])
    buf = ""
    dead = False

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
        answered = 0
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline and not dead:
            if len(PASSWORD.findall(buf[start:])) > answered:
                answered += 1
                send(password)
                continue
            if re.search(pattern, after_echo(start), re.M):
                return True, start
            read(0.2)
        return False, start

    ok_all = True
    wait_for(r"\$ ?$", 60)
    end = time.monotonic() + 2.0  # the terminal settles (raw mode, banner) before the first keystroke
    while time.monotonic() < end:
        read(0.2)
    for command, expect in script:
        start = len(buf)
        send(command)
        ok, _ = wait_for(rf"(?:{expect})|^(?:ERROR|Error)\b", 240, start)
        # let trailing output and the next prompt arrive
        end = time.monotonic() + 1.0
        while time.monotonic() < end:
            read(0.2)
        output = buf[start:]
        matched = ok and re.search(expect, after_echo(start), re.M) is not None
        ok_all &= matched
        print(json.dumps({"command": command if password not in command else "<redacted>", "output": output.strip(), "ok": matched}),
              flush=True)
        if not matched or dead:
            ok_all &= not dead
            break
    send("exit")
    end = time.monotonic() + 10
    while time.monotonic() < end:
        if not read(0.5):
            done, _ = os.waitpid(pid, os.WNOHANG)
            if done:
                break
    sys.exit(0 if ok_all else 1)


if __name__ == "__main__":
    main()
