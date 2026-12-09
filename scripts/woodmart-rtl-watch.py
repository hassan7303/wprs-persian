#!/usr/bin/env python3
"""Poll woodmart-rtl for changes, release-build, restart wprs on 8081."""

from __future__ import annotations

import os
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
THEME = ROOT / "wp-content" / "themes" / "woodmart-rtl"
LOG = Path(os.environ.get("WPRS_WATCH_LOG", "/tmp/woodmart-rtl-watch.log"))
PIDFILE = Path(os.environ.get("WPRS_PIDFILE", "/tmp/wprs-8081.pid"))
CFG = Path(os.environ.get("WPRS_CONFIG", ROOT / "wprs.serve.toml"))
BIN = ROOT / "target" / "release" / "wprs"
POLL = float(os.environ.get("WPRS_WATCH_POLL", "2"))
DEBOUNCE = float(os.environ.get("WPRS_WATCH_DEBOUNCE", "2"))

SKIP_PARTS = {".sqlite", ".log", ".tmp", "/target/", "/.git/"}


def log(msg: str) -> None:
    line = f"[{time.strftime('%Y-%m-%dT%H:%M:%S')}] {msg}"
    print(line, flush=True)
    with LOG.open("a", encoding="utf-8") as f:
        f.write(line + "\n")


def snapshot() -> dict[str, float]:
    out: dict[str, float] = {}
    for path in THEME.rglob("*"):
        if not path.is_file():
            continue
        s = str(path)
        if any(p in s for p in SKIP_PARTS):
            continue
        try:
            out[s] = path.stat().st_mtime
        except OSError:
            pass
    return out


def kill_existing() -> None:
    if PIDFILE.exists():
        try:
            old = int(PIDFILE.read_text().strip())
            os.kill(old, signal.SIGTERM)
            time.sleep(1)
            try:
                os.kill(old, signal.SIGKILL)
            except ProcessLookupError:
                pass
        except (ValueError, ProcessLookupError, PermissionError):
            pass
    subprocess.run(
        ["pkill", "-f", "wprs serve --config=wprs.serve.toml"],
        check=False,
        capture_output=True,
    )
    time.sleep(1)


def restart_wprs() -> None:
    kill_existing()
    proc = subprocess.Popen(
        [str(BIN), "serve", f"--config={CFG}", "--listen", "0.0.0.0:8081"],
        cwd=str(ROOT),
        stdout=open("/tmp/wprs-8081.log", "a"),
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )
    PIDFILE.write_text(str(proc.pid))
    log(f"started wprs pid={proc.pid} on 0.0.0.0:8081")


def build_and_restart() -> None:
    log("building wprs-theme-woodmart-rtl (+ wprs)")
    env = os.environ.copy()
    r1 = subprocess.run(
        ["cargo", "build", "--release", "-p", "wprs-theme-woodmart-rtl"],
        cwd=str(ROOT),
        env=env,
    )
    if r1.returncode != 0:
        log("build FAILED (theme) — keeping current process")
        return
    r2 = subprocess.run(
        ["cargo", "build", "--release", "-p", "wprs"],
        cwd=str(ROOT),
        env=env,
    )
    if r2.returncode != 0:
        log("build FAILED (wprs) — keeping current process")
        return
    log("build ok — restarting")
    restart_wprs()


def port_open() -> bool:
    import socket

    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.settimeout(0.5)
        return s.connect_ex(("127.0.0.1", 8081)) == 0


def main() -> int:
    LOG.parent.mkdir(parents=True, exist_ok=True)
    log(f"watcher start — polling {THEME} every {POLL}s")
    if not port_open():
        if BIN.is_file():
            restart_wprs()
        else:
            build_and_restart()
    prev = snapshot()
    while True:
        time.sleep(POLL)
        cur = snapshot()
        if cur != prev:
            log(f"change detected ({len(cur)} files tracked)")
            time.sleep(DEBOUNCE)
            prev = snapshot()
            build_and_restart()
            prev = snapshot()
    return 0


if __name__ == "__main__":
    sys.exit(main())
