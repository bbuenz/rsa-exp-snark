//! Prove knowledge of secret exponents `e_i` with `g^{e_i} mod N` (RSA-2048
//! modular exponentiation) using the GR1CS-native SNARKs Garuda and Pari from
//! <https://github.com/alireza-shirzad/garuda-pari>.
//!
//! The circuit is `ark_r1cs_std::fields::emulated_fp::rsa_exp::RsaExpCircuit`,
//! built on the local r1cs-std checkout.
//!
//! Usage: `cargo run --release [-- <exp_bits> <num_exponentiations> <garuda|pari|both> <interp|schoolbook> <witness|const>]`
//!
//! `interp` (default) uses the constraint-optimized multiplication (2k-1
//! interpolation checks); `schoolbook` uses the plain quadratic convolution
//! (k^2 multiplication constraints).
//!
//! The base is either a random secret 2048-bit witness (`witness`, default)
//! or the constant 2 baked into the circuit (`const`).
//!
//! Besides the human-readable output, each SNARK run prints one line
//! `CSV,<exp_bits>,<num_exps>,<mul>,<base>,<constraints>,<snark>,<keygen_s>,<prove_s>,<verify_ms>,<verified>`
//! for consumption by `bench.sh`.

use ark_bls12_381::{Bls12_381, Fr};
use ark_r1cs_std::fields::emulated_fp::rsa_exp::{sample_rsa_modulus_2048, MulMode, RsaExpCircuit};
use ark_relations::gr1cs::{ConstraintSynthesizer, ConstraintSystem, OptimizationGoal};
use ark_std::rand::{rngs::StdRng, RngCore, SeedableRng};
use garuda::Garuda;
use num_bigint::BigUint;
use pari::Pari;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let exp_bits: usize = args.get(1).map_or(16, |s| s.parse().unwrap());
    let num_exps: usize = args.get(2).map_or(2, |s| s.parse().unwrap());
    let which = args.get(3).map_or("both", |s| s.as_str()).to_lowercase();
    let mul = args.get(4).map_or("interp", |s| s.as_str()).to_lowercase();
    let mul_mode = match mul.as_str() {
        "interp" | "interpolated" | "opt" => MulMode::Interpolated,
        "schoolbook" | "naive" | "quadratic" => MulMode::Schoolbook,
        other => panic!("unknown multiplication mode: {other} (use interp|schoolbook)"),
    };
    let base_arg = args.get(5).map_or("witness", |s| s.as_str()).to_lowercase();
    let base_witness = match base_arg.as_str() {
        "witness" | "secret" => true,
        "const" | "constant" | "public" => false,
        other => panic!("unknown base mode: {other} (use witness|const)"),
    };

    let mut rng = StdRng::seed_from_u64(0);

    println!("Sampling deterministic 2048-bit RSA modulus N = p*q ...");
    let n = sample_rsa_modulus_2048();
    let g = if base_witness {
        // A random full-width secret base < N.
        let mut bytes = vec![0u8; 256];
        rng.fill_bytes(&mut bytes);
        BigUint::from_bytes_le(&bytes) % &n
    } else {
        BigUint::from(2u64)
    };

    // Random secret exponents of `exp_bits` bits each.
    let exponents: Vec<BigUint> = (0..num_exps)
        .map(|_| {
            let mut bytes = vec![0u8; exp_bits.div_ceil(8)];
            rng.fill_bytes(&mut bytes);
            BigUint::from_bytes_le(&bytes) & ((BigUint::from(1u8) << exp_bits) - 1u8)
        })
        .collect();

    let circuit =
        RsaExpCircuit::<Fr>::new_with_mode(n, g, exp_bits, exponents, mul_mode, base_witness);

    // Synthesize once just to report the circuit size.
    let cs = ConstraintSystem::<Fr>::new_ref();
    cs.set_optimization_goal(OptimizationGoal::Constraints);
    circuit.clone().generate_constraints(cs.clone()).unwrap();
    assert!(cs.is_satisfied().unwrap(), "circuit must be satisfiable");
    let num_constraints = cs.num_constraints();
    println!(
        "RSA-2048, {num_exps} x {exp_bits}-bit exponentiation(s), {mul} mul, {base_arg} base: {num_constraints} constraints, {} witnesses",
        cs.num_witness_variables(),
    );

    // The circuit has no public inputs (modulus and base are baked-in
    // constants; exponents and results are witnesses).
    let public_input: [Fr; 0] = [];

    if which == "garuda" || which == "both" {
        println!("\n=== Garuda (zk) over BLS12-381 ===");
        let t = Instant::now();
        let (pk, vk) = Garuda::<Bls12_381>::keygen(circuit.clone(), true, &mut rng);
        let keygen = t.elapsed();
        println!("keygen: {keygen:.2?}");

        let t = Instant::now();
        let proof = Garuda::prove(&pk, Some(&mut rng), circuit.clone()).unwrap();
        let prove = t.elapsed();
        println!("prove:  {prove:.2?}");

        let t = Instant::now();
        let ok = Garuda::verify(&proof, &vk, &public_input);
        let verify = t.elapsed();
        println!("verify: {verify:.2?} -> {ok}");
        println!(
            "CSV,{exp_bits},{num_exps},{mul},{base_arg},{num_constraints},garuda,{:.3},{:.3},{:.3},{ok}",
            keygen.as_secs_f64(),
            prove.as_secs_f64(),
            verify.as_secs_f64() * 1e3,
        );
        assert!(ok, "Garuda verification failed");
    }

    if which == "pari" || which == "both" {
        println!("\n=== Pari over BLS12-381 ===");
        let t = Instant::now();
        let (pk, vk) = Pari::<Bls12_381>::keygen(circuit.clone(), &mut rng);
        let keygen = t.elapsed();
        println!("keygen: {keygen:.2?}");

        let t = Instant::now();
        let proof = Pari::prove(circuit.clone(), &pk).unwrap();
        let prove = t.elapsed();
        println!("prove:  {prove:.2?}");

        let t = Instant::now();
        let ok = Pari::verify(&proof, &vk, &public_input);
        let verify = t.elapsed();
        println!("verify: {verify:.2?} -> {ok}");
        println!(
            "CSV,{exp_bits},{num_exps},{mul},{base_arg},{num_constraints},pari,{:.3},{:.3},{:.3},{ok}",
            keygen.as_secs_f64(),
            prove.as_secs_f64(),
            verify.as_secs_f64() * 1e3,
        );
        assert!(ok, "Pari verification failed");
    }
}
