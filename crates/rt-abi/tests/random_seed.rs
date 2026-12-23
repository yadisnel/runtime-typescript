//! The generator of `Math.random` (019 FR-006, JD-013): xoshiro256**, whose state is four words of splitmix64. The
//! numbers come from another implementation, checked with the published outputs of both algorithms.

use rt_abi::math_entry::{rt_math_random, set_random_seed};

fn first_of(seed: u64) -> [f64; 4] {
    set_random_seed(seed);
    [(); 4].map(|()| rt_math_random())
}

fn bits(numbers: [f64; 4]) -> [u64; 4] {
    numbers.map(f64::to_bits)
}

#[test]
fn a_seed_gives_the_numbers_of_xoshiro256() {
    let of_0 = [0.601_262_999_417_904_8, 0.747_774_092_547_239_8, 0.103_019_989_395_036_32, 0.416_589_077_829_645_6];
    let of_42 = [0.083_862_971_059_882_16, 0.378_980_250_662_668_6, 0.680_043_411_028_139_4, 0.924_692_945_325_387_6];
    assert_eq!(bits(first_of(0)), bits(of_0));
    assert_eq!(bits(first_of(42)), bits(of_42));
    assert_eq!(bits(first_of(0)), bits(of_0), "the same seed again");
}

#[test]
fn a_seed_is_of_its_core() {
    set_random_seed(0);
    let expected = rt_math_random();
    set_random_seed(0);
    let other = std::thread::spawn(|| rt_math_random()).join().expect("a number");
    assert_eq!(rt_math_random().to_bits(), expected.to_bits());
    assert_ne!(other.to_bits(), expected.to_bits());
}
