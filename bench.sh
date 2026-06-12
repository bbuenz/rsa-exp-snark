#!/usr/bin/env bash
# Run the RSA-2048 modular-exponentiation SNARK evaluation and collect results
# into results.csv (plus a table on stdout).
#
# Usage:
#   ./bench.sh                       # default sweep: 8,1  16,2  64,2
#   CONFIGS="256,2" ./bench.sh       # custom sweep, "<exp_bits>,<num_exps>" pairs
#   SNARK=garuda ./bench.sh          # garuda | pari | both (default both)
#   MUL=schoolbook ./bench.sh        # interp | schoolbook (default interp)
#   BASE=const ./bench.sh            # witness | const (default witness: secret 2048-bit base)
#
# The full-size data point (two 256-bit exponentiations, ~5.7M constraints)
# takes ~15 min per SNARK: CONFIGS="256,2" SNARK=garuda ./bench.sh
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
cd "$HERE"

CONFIGS="${CONFIGS:-8,1 16,2 64,2}"
SNARK="${SNARK:-both}"
MUL="${MUL:-interp}"
BASE="${BASE:-witness}"
OUT="${OUT:-results.csv}"

./setup.sh

echo "exp_bits,num_exps,mul,base,constraints,snark,keygen_s,prove_s,verify_ms,verified" > "$OUT"
for cfg in $CONFIGS; do
    bits="${cfg%,*}"
    n="${cfg#*,}"
    echo
    echo "===== $n x $bits-bit exponentiation(s), snark=$SNARK, mul=$MUL, base=$BASE ====="
    ./target/release/rsa-exp-snark "$bits" "$n" "$SNARK" "$MUL" "$BASE" \
        | tee /dev/stderr | grep '^CSV,' | cut -d, -f2- >> "$OUT" \
        || { echo "run failed for $cfg" >&2; exit 1; }
done

echo
echo "===== Results ($OUT) ====="
column -s, -t < "$OUT"
