# rsa-exp-snark

Proves knowledge of secret exponents `e_i` such that `g^{e_i} mod N` for a
2048-bit RSA modulus `N`, using the GR1CS-native SNARKs **Garuda** and **Pari**
from [alireza-shirzad/garuda-pari](https://github.com/alireza-shirzad/garuda-pari).

The circuit is `RsaExpCircuit`
(`ark_r1cs_std::fields::emulated_fp::rsa_exp`), which reuses r1cs-std's
emulated-field limb arithmetic with a composite modulus. It has no public
inputs: the modulus is a circuit constant; exponents, results, and (by
default) the base are witnesses.

## Quick start (self-contained)

```sh
./bench.sh
```

This calls `setup.sh` (clones and patches the three sibling repos below if
missing, then builds), runs a sweep of circuit sizes through both SNARKs, and
writes `results.csv` plus a table to stdout.

Knobs (environment variables):

```sh
CONFIGS="8,1 16,2 64,2"   # "<exp_bits>,<num_exps>" pairs (default shown)
SNARK=both                # garuda | pari | both
MUL=interp                # interp | schoolbook (see below)
BASE=witness              # witness: random secret 2048-bit base (default)
                          # const:   base 2 baked into the circuit
OUT=results.csv

# the full-size data point (two 256-bit exps, ~5.7M constraints):
CONFIGS="256,2" SNARK=garuda ./bench.sh
```

Single run, human-readable output only:

```sh
cargo run --release -- <exp_bits> <num_exps> <garuda|pari|both> <interp|schoolbook> <witness|const>
```

`MUL` selects how each 2048x2048-bit modular multiplication constrains the
limb products, mirroring the two variants of arkworks'
`EmulatedFpVar::mul_without_reduce` (which couples the limb size to the
strategy via `OptimizationType`):

- `interp` (default, = upstream `Constraints` mode): 128 limbs x 16 bits;
  witness the 2k-1 product limbs and pin them with 2k-1
  polynomial-evaluation checks — 5,500 constraints per modmul, dominated by
  the quotient/remainder/carry bit decompositions. Few constraints, but
  dense (255-term) rows.
- `schoolbook` (= upstream `Weight` mode): 26 limbs x 79 bits; plain
  quadratic convolution, one multiplication constraint per limb pair
  (k^2 = 676) — 8,930 constraints per modmul. More constraints, but sparse
  rows (Garuda strongly prefers this).

`cargo run --release --example breakdown` prints the per-building-block
constraint costs for both modes.

## Layout / dependency wiring

`setup.sh` materializes these sibling checkouts (existing directories are left
untouched; see the `[patch]` sections in `Cargo.toml` for why each exists):

- `../r1cs-std` — upstream `arkworks-rs/r1cs-std` @ `45e4e26` +
  `patches/r1cs-std-rsa-circuit.patch` (the RSA circuit,
  `src/fields/emulated_fp/rsa_exp.rs`). `ark-crypto-primitives` is patched onto
  this same copy, so it must stay API-compatible with upstream master.
- `../garuda-pari` — `alireza-shirzad/garuda-pari` @ `3db79ad` +
  `patches/garuda-ark05-compat.patch` (3 affine-negation fixes in
  `garuda/src/epc/multilinear.rs`; ark-ec 0.5's `AffineRepr: Neg` lacks
  `Output = Self`, which garuda relies on from unreleased algebra git).
- `../crypto-primitives` — `arkworks-rs/crypto-primitives` @ `39fb17b`, the
  last rev on the released ark-* 0.5 stack (master needs the unreleased
  algebra 0.6 `SmallFp` API).

Everything resolves to a single ark-* 0.5 stack with `ark-relations` 0.5.1
(GR1CS) from the `arkworks-rs/snark` git.

## Sample results (M-series MacBook 32GB, BLS12-381)

Constant base, interpolated mul:

| circuit | constraints | SNARK | keygen | prove | verify |
|---|---|---|---|---|---|
| 1 × 8-bit exp | 92,977 | Garuda (zk) | 3.99 s | 2.64 s | 12.8 ms |
| 1 × 8-bit exp | 92,977 | Pari | 4.32 s | 4.60 s | 1.6 ms |
| 2 × 16-bit exp | 359,938 | Garuda (zk) | 17.4 s | 12.4 s | 13.5 ms |
| 2 × 16-bit exp | 359,938 | Pari | 17.4 s | 23.7 s | 1.6 ms |

Secret witness base, schoolbook (Weight) mul, Garuda (zk) — Garuda's fastest
configuration (sparse rows beat the interpolated mode's dense 255-term rows
despite ~1.6x more constraints):

| exp bits | constraints | keygen | prove | verify |
|---|---|---|---|---|
| 8 | 150,632 | 2.1 s | 0.57 s | 13 ms |
| 32 | 579,920 | 8.2 s | 2.2 s | 14 ms |
| 64 | 1,152,304 | 18.9 s | 4.35 s | 14 ms |
| 128 | 2,297,072 | 32.3 s | 9.11 s | 17 ms |
| 256 | 4,586,608 | 71.4 s | 16.7 s | 16 ms |
| 352 | 6,303,760 | 83.9 s | 21.1 s | 19 ms |
| 2 × 256 | 9,171,142 | 155.3 s | 36.8 s | 16 ms |
| 2 × 352 | 12,605,446 | 180.8 s | 54.1 s | 17 ms |

Single- vs multithreaded proving (`./thread-bench.sh`; keygen multithreaded
once, proving key cached and reused): 1 × 352-bit, schoolbook, witness base —
prove 20.2 s on 10 threads vs 69.2 s on 1 thread (3.42x; the prove path
includes ~13 s of serial witness generation common to both).

Memory ceiling on 32 GB scales with matrix *density*, not constraint count:
the 2 × 256-bit *interpolated* instance (5.6M constraints, dense 255-term
rows) OOMs during Garuda keygen (GR1CS instance outlining), while the 9.2M
constraint schoolbook instance (sparse ~3-term rows) fits comfortably.
