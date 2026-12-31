#!/usr/bin/env bash
# Serialized GPU queue: runs bench.py on each config in order, one GPU job at a time across all callers.
#   queue.sh ctl-a cand ctl-b            # interleave controls around each candidate
#   BENCH_FLAGS="--long 131072" queue.sh cand
# Detach on Linux:
#   setsid nohup bash queue.sh ctl-a cand ctl-b > queue.log 2>&1 < /dev/null & disown
# Detach on Windows git-bash:
#   nohup bash queue.sh ctl-a cand ctl-b > queue.log 2>&1 < /dev/null & disown
# Run from your experiment directory (the one holding configs/ and ledger.jsonl).
set -euo pipefail

if [ "${1:-}" = "-h" ] || [ "${1:-}" = "--help" ]; then
  cat <<'EOF'
Usage: queue.sh <config-name> [config-name ...]

Serialized GPU benchmark queue: runs bench.py on configs/<name>.json one job at a time.
Environment variables:
  PYTHON       Override Python interpreter path
  QUEUE_LOCK   Override lock file path (default: <TEMP>/inference-hillclimb.lock)
  BENCH        Override path to bench.py
  BENCH_FLAGS  Extra flags forwarded to bench.py run
EOF
  exit 0
fi

resolve_python() {
  if [ -n "${PYTHON:-}" ] && "$PYTHON" -c "import sys" >/dev/null 2>&1; then
    printf '%s' "$PYTHON"; return
  fi
  for cand in "$(command -v python 2>/dev/null || true)" "$(command -v python3 2>/dev/null || true)" \
              "/c/Users/${USERNAME:-${USER:-}}/AppData/Local/Programs/Python/Python312/python.exe"; do
    if [ -n "$cand" ] && "$cand" -c "import sys" >/dev/null 2>&1; then
      printf '%s' "$cand"; return
    fi
  done
  echo "python3"
}

PY_BIN=$(resolve_python)
TMP_DIR=${TEMP:-${TMP:-/tmp}}
if command -v cygpath >/dev/null 2>&1; then
  TMP_DIR=$(cygpath -u "$TMP_DIR" 2>/dev/null || printf '%s' "$TMP_DIR")
fi
LOCK=${QUEUE_LOCK:-"$TMP_DIR/inference-hillclimb.lock"}
BENCH_SCRIPT=${BENCH:-"$(dirname "$0")/bench.py"}

run_queue_items() {
  for n in "$@"; do
    "$PY_BIN" "$BENCH_SCRIPT" run "configs/$n.json" ${BENCH_FLAGS:-} > "runs-$n.log" 2>&1
    echo "done $n: $(tail -c 300 "runs-$n.log" | tr '\n' ' ' | cut -c1-200)"
  done
  echo QUEUE_DONE "$@"
}

if command -v flock >/dev/null 2>&1; then
  exec 9>"$LOCK"; flock 9
  run_queue_items "$@"
else
  "$PY_BIN" - "$LOCK" "$BENCH_SCRIPT" "${BENCH_FLAGS:-}" "$@" <<'PYEOF'
import os, subprocess, sys
lock_path, bench_script, bench_flags, *items = sys.argv[1:]
os.makedirs(os.path.dirname(lock_path) or ".", exist_ok=True)
f = open(lock_path, "a+")
if os.name == "nt":
    import msvcrt
    f.seek(0)
    if os.path.getsize(lock_path) == 0:
        f.write("0")
        f.flush()
    f.seek(0)
    msvcrt.locking(f.fileno(), msvcrt.LK_LOCK, 1)
else:
    import fcntl
    fcntl.flock(f.fileno(), fcntl.LOCK_EX)
try:
    extra = bench_flags.split() if bench_flags.strip() else []
    for n in items:
        log_path = f"runs-{n}.log"
        with open(log_path, "w", encoding="utf-8", errors="replace") as lf:
            rc = subprocess.run([sys.executable, bench_script, "run", f"configs/{n}.json", *extra], stdout=lf, stderr=subprocess.STDOUT).returncode
        tail = open(log_path, encoding="utf-8", errors="replace").read()[-300:].replace("\n", " ")[:200]
        print(f"done {n} (rc={rc}): {tail}", flush=True)
    print("QUEUE_DONE", *items, flush=True)
finally:
    if os.name == "nt":
        f.seek(0)
        msvcrt.locking(f.fileno(), msvcrt.LK_UNLCK, 1)
    else:
        fcntl.flock(f.fileno(), fcntl.LOCK_UN)
    f.close()
PYEOF
fi
