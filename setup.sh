#!/usr/bin/env bash
# One-time setup: clone and patch the three sibling repos this crate builds
# against (see [patch] sections in Cargo.toml). Idempotent — existing
# directories are left untouched, so a locally-developed r1cs-std (or
# garuda-pari) checkout takes precedence over a fresh clone.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
HERE="$(cd "$(dirname "$0")" && pwd)"

# r1cs-std: upstream master (45e4e26) + the RSA modular-exponentiation circuit.
R1CS_STD_REV=45e4e26
# garuda-pari: main (3db79ad) + 3-line fix to build on released ark-* 0.5.
GARUDA_PARI_REV=3db79ad
# crypto-primitives: last rev on the ark-* 0.5 stack (master needs the
# unreleased algebra 0.6 `SmallFp` API).
CRYPTO_PRIMITIVES_REV=39fb17b

if [ ! -d "$ROOT/r1cs-std" ]; then
    echo "--- Cloning arkworks-rs/r1cs-std @ $R1CS_STD_REV + RSA circuit patch"
    git clone https://github.com/arkworks-rs/r1cs-std.git "$ROOT/r1cs-std"
    git -C "$ROOT/r1cs-std" checkout -q "$R1CS_STD_REV"
    git -C "$ROOT/r1cs-std" apply "$HERE/patches/r1cs-std-rsa-circuit.patch"
else
    echo "--- $ROOT/r1cs-std exists, leaving as is"
fi

if [ ! -d "$ROOT/garuda-pari" ]; then
    echo "--- Cloning alireza-shirzad/garuda-pari @ $GARUDA_PARI_REV + ark-0.5 compat patch"
    git clone https://github.com/alireza-shirzad/garuda-pari.git "$ROOT/garuda-pari"
    git -C "$ROOT/garuda-pari" checkout -q "$GARUDA_PARI_REV"
    git -C "$ROOT/garuda-pari" apply "$HERE/patches/garuda-ark05-compat.patch"
else
    echo "--- $ROOT/garuda-pari exists, leaving as is"
fi

if [ ! -d "$ROOT/crypto-primitives" ]; then
    echo "--- Cloning arkworks-rs/crypto-primitives @ $CRYPTO_PRIMITIVES_REV"
    git clone https://github.com/arkworks-rs/crypto-primitives.git "$ROOT/crypto-primitives"
    git -C "$ROOT/crypto-primitives" checkout -q "$CRYPTO_PRIMITIVES_REV"
else
    echo "--- $ROOT/crypto-primitives exists, leaving as is"
fi

echo "--- Building (release)"
cargo build --release --manifest-path "$HERE/Cargo.toml"
echo "--- Setup complete. Run the evaluation with: $HERE/bench.sh"
