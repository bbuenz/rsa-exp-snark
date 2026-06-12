//! Print the limb parameters arkworks selects for each optimization goal.
use ark_bls12_381::Fr;
use ark_ff::PrimeField;
use ark_r1cs_std::fields::emulated_fp::params::{get_params, OptimizationType};

fn main() {
    for (name, t) in [
        ("Constraints", OptimizationType::Constraints),
        ("Weight     ", OptimizationType::Weight),
    ] {
        let p = get_params(2048, Fr::MODULUS_BIT_SIZE as usize, t);
        println!(
            "{name}: {} limbs x {} bits  (k^2 = {})",
            p.num_limbs,
            p.bits_per_limb,
            p.num_limbs * p.num_limbs
        );
    }
}
