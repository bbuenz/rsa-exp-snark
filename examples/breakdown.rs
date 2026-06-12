//! Constraint-cost breakdown of the RSA circuit's building blocks, to sanity
//! check the totals reported by the main binary.

use ark_bls12_381::Fr;
use ark_ff::PrimeField;
use ark_r1cs_std::fields::emulated_fp::params::{get_params, OptimizationType};
use ark_r1cs_std::fields::emulated_fp::rsa_exp::{sample_rsa_modulus_2048, MulMode, RsaModulus};
use ark_relations::gr1cs::{ConstraintSystem, OptimizationGoal};
use num_bigint::BigUint;

fn main() {
    let params = get_params(
        2048,
        Fr::MODULUS_BIT_SIZE as usize,
        OptimizationType::Constraints,
    );
    println!(
        "limb parameters for 2048-bit values in BLS12-381 Fr ({} bits): {} limbs x {} bits",
        Fr::MODULUS_BIT_SIZE,
        params.num_limbs,
        params.bits_per_limb
    );

    let n = sample_rsa_modulus_2048();
    println!("modulus bits: {}", n.bits());

    for mode in [MulMode::Interpolated, MulMode::Schoolbook] {
        println!("\n--- mul mode: {mode:?} ---");
        let cs = ConstraintSystem::<Fr>::new_ref();
        cs.set_optimization_goal(OptimizationGoal::Constraints);
        let m = RsaModulus::<Fr>::new_with_mode(cs.clone(), n.clone(), mode);

        // A full-width 2048-bit witness operand (top bit set).
        let a_val = (BigUint::from(1u8) << 2047) | BigUint::from(0x1234_5678u64);
        let a = m.witness_normal_form(&a_val).unwrap();
        let c0 = cs.num_constraints();
        println!("allocate one range-checked 2048-bit witness: {c0} constraints");

        let sq = m.mul_mod(&a, &a).unwrap();
        let c1 = cs.num_constraints();
        println!(
            "one 2048x2048-bit multiplication mod N:        {} constraints",
            c1 - c0
        );

        let b = m.constant(&BigUint::from(2u8));
        let _ = m.mul_mod(&sq, &b).unwrap();
        let c2 = cs.num_constraints();
        println!(
            "one mul mod N by a constant operand:           {} constraints",
            c2 - c1
        );

        m.enforce_lt_modulus(&sq).unwrap();
        println!(
            "canonical reduction check (x < N):             {} constraints",
            cs.num_constraints() - c2
        );

        // Cross-check the witness against native arithmetic.
        assert_eq!(m.to_biguint(&sq), (&a_val * &a_val) % &n);
        assert!(cs.is_satisfied().unwrap());
        println!("witness matches native bigint arithmetic; constraint system satisfied");

        let per_bit = 2 * (c1 - c0);
        println!(
            "\nsquare-and-multiply cost: ~{per_bit} constraints per exponent bit\n\
         => 8-bit exp ~ {}, 256-bit exp ~ {}, 2x256-bit ~ {}",
            8 * per_bit,
            256 * per_bit,
            2 * 256 * per_bit
        );
    }
}
