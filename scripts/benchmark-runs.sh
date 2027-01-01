#!/usr/bin/env bash
set -euo pipefail
set -m

cd "$(dirname "$0")/.."

runs="${RUNS:-4}"
load_seconds="${LOAD_SECONDS:-30}"
stream_seconds="${STREAM_SECONDS:-15}"
results_dir="${RESULTS_DIR:-results}"
summary="${SUMMARY_FILE:-target/benchmark-summary.md}"
runner="${BENCH_RUNNER:-local}"
bin=target/release
runs_dir="$(mktemp -d)"
servers=()

cleanup() {
  for pid in ${servers[@]+"${servers[@]}"}; do
    kill -- "-$pid" 2>/dev/null || true
  done
  rm -rf "$runs_dir"
}
trap cleanup EXIT

require_free_port() {
  if curl -s -o /dev/null "http://localhost:$1"; then
    echo "Port $1 is already in use. Stop that server first." >&2
    exit 1
  fi
}

start_server() {
  (cd "$1" && exec pnpm run start) >"$runs_dir/$(basename "$1").log" 2>&1 &
  servers+=("$!")
}

wait_for_server() {
  for _ in $(seq 60); do
    if curl -sf -o /dev/null "http://localhost:$2/stream"; then return; fi
    sleep 1
  done
  echo "$1 did not start:" >&2
  cat "$runs_dir/$1.log" >&2
  exit 1
}

order_for() {
  if (($1 % 2 == 0)); then echo "--nextjs-first"; fi
}

require_free_port 3000
require_free_port 3001
cargo build --release --manifest-path tools/benchmark/Cargo.toml

for run in $(seq "$runs"); do
  rm -rf apps/rari/dist apps/nextjs/.next
  "$bin/build-times" --results-dir "$runs_dir/run-$run" $(order_for "$run")
done

start_server apps/rari
start_server apps/nextjs
wait_for_server rari 3000
wait_for_server nextjs 3001

for run in $(seq "$runs"); do
  out="$runs_dir/run-$run"
  order="$(order_for "$run")"
  "$bin/performance" --results-dir "$out" $order
  "$bin/load-test" --results-dir "$out" --duration "$load_seconds" $order
  "$bin/streaming" --results-dir "$out" --duration "$stream_seconds" $order
done

"$bin/report" --runs-dir "$runs_dir" --results-dir "$results_dir" --summary "$summary" --runner "$runner"
