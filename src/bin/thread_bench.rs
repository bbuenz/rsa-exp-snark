//! Measure Garuda proving time multithreaded vs single-threaded.
//!
//! Setup (keygen) runs once, multithreaded, and the resulting proving key is
//! cached in memory and reused for both prove measurements. The
//! single-threaded prove runs inside a dedicated 1-thread rayon pool
//! (`ThreadPool::install`), so all `par_iter` work in the prover executes on
//! one thread without touching the global pool.
//!
//! Usage:
//! ```text
//! cargo run --release --bin thread_bench -- [exp_bits] [num_exps] [interp|schoolbook] [witness|const]
//! ```
//! Defaults: 352 1 schoolbook witness.

use ark_bls12_381::{Bls12_381, Fr};
use ark_r1cs_std::fields::emulated_fp::rsa_exp::{sample_rsa_modulus_2048, MulMode, RsaExpCircuit};
use ark_relations::gr1cs::{ConstraintSynthesizer, ConstraintSystem, OptimizationGoal};
use ark_std::rand::{rngs::StdRng, RngCore, SeedableRng};
use garuda::Garuda;
use num_bigint::BigUint;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let exp_bits: usize = args.get(1).map_or(352, |s| s.parse().unwrap());
    let num_exps: usize = args.get(2).map_or(1, |s| s.parse().unwrap());
    let mul = args.get(3).map_or("schoolbook", |s| s.as_str()).to_lowercase();
    let mul_mode = match mul.as_str() {
        "interp" | "interpolated" | "opt" => MulMode::Interpolated,
        "schoolbook" | "naive" | "quadratic" => MulMode::Schoolbook,
        other => panic!("unknown multiplication mode: {other} (use interp|schoolbook)"),
    };
    let base_arg = args.get(4).map_or("witness", |s| s.as_str()).to_lowercase();
    let base_witness = match base_arg.as_str() {
        "witness" | "secret" => true,
        "const" | "constant" | "public" => false,
        other => panic!("unknown base mode: {other} (use witness|const)"),
    };

    let mut rng = StdRng::seed_from_u64(0);

    println!("Sampling deterministic 2048-bit RSA modulus N = p*q ...");
    let n = sample_rsa_modulus_2048();
    let g = if base_witness {
        let mut bytes = vec![0u8; 256];
        rng.fill_bytes(&mut bytes);
        BigUint::from_bytes_le(&bytes) % &n
    } else {
        BigUint::from(2u64)
    };
    let exponents: Vec<BigUint> = (0..num_exps)
        .map(|_| {
            let mut bytes = vec![0u8; exp_bits.div_ceil(8)];
            rng.fill_bytes(&mut bytes);
            BigUint::from_bytes_le(&bytes) & ((BigUint::from(1u8) << exp_bits) - 1u8)
        })
        .collect();
    let circuit =
        RsaExpCircuit::<Fr>::new_with_mode(n, g, exp_bits, exponents, mul_mode, base_witness);

    let cs = ConstraintSystem::<Fr>::new_ref();
    cs.set_optimization_goal(OptimizationGoal::Constraints);
    circuit.clone().generate_constraints(cs.clone()).unwrap();
    assert!(cs.is_satisfied().unwrap());
    println!(
        "RSA-2048, {num_exps} x {exp_bits}-bit exponentiation(s), {mul} mul, {base_arg} base: {} constraints",
        cs.num_constraints()
    );
    drop(cs);

    let max_threads = rayon::current_num_threads();

    // --- Setup: multithreaded, done once, pk/vk cached in memory. ---
    println!("\n--- Garuda keygen ({max_threads} threads) ---");
    let t = Instant::now();
    let (pk, vk) = Garuda::<Bls12_381>::keygen(circuit.clone(), true, &mut rng);
    let keygen = t.elapsed();
    println!("keygen: {keygen:.2?}");

    // --- Prove: multithreaded (global pool). ---
    println!("\n--- Garuda prove ({max_threads} threads) ---");
    let mut rng_mt = StdRng::seed_from_u64(1);
    let t = Instant::now();
    let proof_mt = Garuda::prove(&pk, Some(&mut rng_mt), circuit.clone()).unwrap();
    let prove_mt = t.elapsed();
    println!("prove:  {prove_mt:.2?}");
    assert!(Garuda::verify(&proof_mt, &vk, &[]), "verification failed");

    // --- Prove: single-threaded (dedicated 1-thread pool). ---
    println!("\n--- Garuda prove (1 thread) ---");
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let mut rng_st = StdRng::seed_from_u64(2);
    let t = Instant::now();
    let proof_st = pool
        .install(|| Garuda::prove(&pk, Some(&mut rng_st), circuit.clone()))
        .unwrap();
    let prove_st = t.elapsed();
    println!("prove:  {prove_st:.2?}");
    assert!(Garuda::verify(&proof_st, &vk, &[]), "verification failed");

    println!(
        "\nsummary: keygen(mt) {:.2}s | prove {max_threads} threads {:.2}s | prove 1 thread {:.2}s | parallel speedup {:.2}x",
        keygen.as_secs_f64(),
        prove_mt.as_secs_f64(),
        prove_st.as_secs_f64(),
        prove_st.as_secs_f64() / prove_mt.as_secs_f64(),
    );
    println!(
        "CSV,{exp_bits},{num_exps},{mul},{base_arg},garuda,{:.3},{:.3},{:.3},{max_threads}",
        keygen.as_secs_f64(),
        prove_mt.as_secs_f64(),
        prove_st.as_secs_f64(),
    );
}
