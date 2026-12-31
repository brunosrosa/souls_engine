#!/usr/bin/env bash
# Print the real memory footprint (bytes) of a model server for bench.py's memory watchdog.
#   mem.sh [CONTAINER|souls|windows] [unified]
# Windows 11 / Souls Engine: queries nvidia-smi compute apps + http://127.0.0.1:9123/health (WDDM vram_used_mb)
# Linux Docker: sums nvidia-smi / drm-resident-* + container cgroup anon RSS.
set -euo pipefail

if [ "${1:-}" = "-h" ] || [ "${1:-}" = "--help" ]; then
  cat <<'EOF'
Usage: mem.sh [CONTAINER|souls|windows] [auto|unified]

Prints the real memory footprint (bytes) of a local model server for bench.py.
- Windows / Souls Engine: queries nvidia-smi compute apps and /health (vram_used_mb).
- Linux Docker: sums GPU memory and container cgroup anon RSS.
EOF
  exit 0
fi

c=${1:-souls}
mode=${2:-auto}
uname_s=$(uname -s 2>/dev/null || echo "")

if [ "$c" = "souls" ] || [ "$c" = "windows" ] || [[ "$uname_s" == MINGW* ]] || [[ "$uname_s" == MSYS* ]] || [[ "$uname_s" == CYGWIN* ]] || ! command -v docker >/dev/null 2>&1; then
  gpu_mb=0
  if command -v nvidia-smi >/dev/null 2>&1; then
    gpu_mb=$(nvidia-smi --query-compute-apps=pid,process_name,used_memory --format=csv,noheader,nounits 2>/dev/null \
      | awk -F',' 'BEGIN{s=0} $2 ~ /llama|souls/ {gsub(/[^0-9]/,"",$3); if($3+0>0) s+=$3} END{print s+0}')
  fi

  health_mb=0
  if command -v curl >/dev/null 2>&1; then
    health_json=$(curl -sf --max-time 2 "http://127.0.0.1:9123/health" 2>/dev/null || true)
    if [ -n "$health_json" ]; then
      health_mb=$(printf '%s' "$health_json" | sed -n 's/.*"vram_used_mb"[[:space:]]*:[[:space:]]*\([0-9][0-9]*\).*/\1/p' | head -n 1)
      health_mb=${health_mb:-0}
    fi
  fi

  max_mb=$gpu_mb
  if [ "${health_mb:-0}" -gt "${max_mb:-0}" ]; then
    max_mb=$health_mb
  fi
  echo $((max_mb * 1048576))
  exit 0
fi

pids=$(docker top "$c" -eo pid 2>/dev/null | tail -n +2 | tr '\n' ' ')
[ -z "$pids" ] && { echo 0; exit 0; }
cid=$(docker inspect -f '{{.Id}}' "$c")
cg=$(ls -d /sys/fs/cgroup/system.slice/docker-"$cid".scope /sys/fs/cgroup/docker/"$cid" 2>/dev/null | head -1 || true)
anon=$(awk '/^anon /{print $2}' "$cg/memory.stat" 2>/dev/null || echo 0)
gpu=0
if [ "$mode" != unified ] && command -v nvidia-smi >/dev/null; then
  for p in $pids; do
    m=$(nvidia-smi --query-compute-apps=pid,used_memory --format=csv,noheader,nounits | awk -F', ' -v p="$p" '$1==p{print $2}')
    gpu=$((gpu + ${m:-0} * 1048576))
  done
else
  declare -A seen
  for p in $pids; do
    for f in /proc/"$p"/fdinfo/*; do
      id=$(awk '/drm-client-id/{print $2}' "$f" 2>/dev/null) || continue
      [ -z "$id" ] && continue; [ -n "${seen[$id]:-}" ] && continue; seen[$id]=1
      kb=$(awk '/drm-resident-/{s+=$2} END{print s+0}' "$f"); gpu=$((gpu + kb * 1024))
    done
  done
fi
echo $((gpu + ${anon:-0}))
