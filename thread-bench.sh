#!/usr/bin/env bash
# Measure Garuda proving time multithreaded vs single-threaded on the RSA
# exponentiation circuit. Setup (keygen) runs once, multithreaded; the cached
# proving key is reused for both prove measurements.
#
# Usage:
#   ./thread-bench.sh                 # default: 1 x 352-bit, schoolbook, witness base
#   EXP_BITS=256 ./thread-bench.sh
#   EXP_BITS=352 NUM_EXPS=2 MUL=interp BASE=const ./thread-bench.sh
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
cd "$HERE"

EXP_BITS="${EXP_BITS:-352}"
NUM_EXPS="${NUM_EXPS:-1}"
MUL="${MUL:-schoolbook}"
BASE="${BASE:-witness}"

./setup.sh
cargo build --release --bin thread_bench
./target/release/thread_bench "$EXP_BITS" "$NUM_EXPS" "$MUL" "$BASE"
