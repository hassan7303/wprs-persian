#!/usr/bin/env bash
# Auto-rebuild woodmart-rtl on save and restart wprs on 0.0.0.0:8081.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
THEME="$ROOT/wp-content/themes/woodmart-rtl"
LOG="${WPRS_WATCH_LOG:-/tmp/woodmart-rtl-watch.log}"
PIDFILE="${WPRS_PIDFILE:-/tmp/wprs-8081.pid}"
CFG="${WPRS_CONFIG:-$ROOT/wprs.serve.toml}"
BIN="$ROOT/target/release/wprs"
DEBOUNCE_SECS="${WPRS_WATCH_DEBOUNCE:-2}"

mkdir -p "$(dirname "$LOG")"
exec >>"$LOG" 2>&1

log() { printf '[%s] %s\n' "$(date -Is)" "$*"; }

restart_wprs() {
  if [[ -f "$PIDFILE" ]]; then
    old="$(cat "$PIDFILE" || true)"
    if [[ -n "${old}" ]] && kill -0 "$old" 2>/dev/null; then
      log "stopping wprs pid=$old"
      kill "$old" 2>/dev/null || true
      sleep 1
      kill -9 "$old" 2>/dev/null || true
    fi
  fi
  # Also clear any leftover serve on 8081 for this config
  pkill -f "wprs serve --config=$CFG" 2>/dev/null || true
  pkill -f "wprs serve --config=wprs.serve.toml" 2>/dev/null || true
  sleep 1
  nohup "$BIN" serve --config="$CFG" --listen 0.0.0.0:8081 >/tmp/wprs-8081.log 2>&1 &
  echo $! >"$PIDFILE"
  log "started wprs pid=$(cat "$PIDFILE") on 0.0.0.0:8081"
}

build_and_restart() {
  log "building wprs-theme-woodmart-rtl (+ wprs binary)"
  if (
    cd "$ROOT"
    cargo build --release -p wprs-theme-woodmart-rtl
    cargo build --release -p wprs
  ); then
    log "build ok — restarting"
    restart_wprs
  else
    log "build FAILED — keeping current process"
  fi
}

if ! command -v inotifywait >/dev/null 2>&1; then
  log "ERROR: inotifywait not found (install inotify-tools)"
  exit 1
fi

log "watcher start — watching $THEME"
# Ensure service is up once at start
if ! ss -lntp 2>/dev/null | grep -q ':8081'; then
  if [[ -x "$BIN" ]]; then
    restart_wprs
  else
    build_and_restart
  fi
fi

while true; do
  inotifywait -r -e modify,create,delete,move \
    --exclude '\.(sqlite|log|tmp)|/target/' \
    "$THEME" >/dev/null 2>&1 || true
  sleep "$DEBOUNCE_SECS"
  # Drain burst of events
  while inotifywait -r -t 1 -e modify,create,delete,move \
    --exclude '\.(sqlite|log|tmp)|/target/' \
    "$THEME" >/dev/null 2>&1; do
    sleep 0.2
  done
  build_and_restart
done
