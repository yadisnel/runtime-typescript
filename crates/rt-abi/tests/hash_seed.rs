//! The seed of the hashes (023 FR-002, SC-003). It is of the process, so these tests are apart from the ones that need
//! the secret that a process picks.

use rt_abi::hash_entry::{OWN_SECRET, Secret, rt_hash_join, rt_integer_hash, set_hash_seed};

/// The table of `std/collections/structures/table.ts` with 10^5 keys: groups of eight slots, of which seven get a key.
const KEYS: usize = 100_000;
const GROUPS: usize = 1 << 14;
const SLOTS: u8 = 8;
/// The bits of a hash that do not choose the group.
const TAG_BITS: u32 = 7;
/// The groups that the prepared keys go to under the seed that is known.
const CROWDED: usize = GROUPS / 16;
const KNOWN_SEED: u64 = 7;

fn group_of(secret: &Secret, key: u64) -> usize {
    usize::try_from(secret.hash(key) >> TAG_BITS).expect("a hash is not negative") & (GROUPS - 1)
}

/// How many groups a search of each key looks at, on average, once the table has them all.
fn mean_probe(secret: &Secret, keys: &[u64]) -> f64 {
    let mut used = vec![0_u8; GROUPS];
    let mut looked = 0_u32;
    for key in keys {
        let mut group = group_of(secret, *key);
        let mut step = 1;
        while used[group] == SLOTS {
            group = (group + step) & (GROUPS - 1);
            step += 1;
        }
        used[group] += 1;
        looked += u32::try_from(step).expect("fewer steps than groups");
    }
    f64::from(looked) / f64::from(u32::try_from(keys.len()).expect("10^5 keys"))
}

#[test]
fn keys_prepared_for_a_known_seed_do_not_crowd_another_table() {
    let known = Secret::of_seed(KNOWN_SEED);
    let keys: Vec<u64> = (0..).filter(|key| group_of(&known, *key) < CROWDED).take(KEYS).collect();

    let under_the_known_seed = mean_probe(&known, &keys);
    let under_another = mean_probe(&Secret::of_seed(KNOWN_SEED + 1), &keys);

    assert!(under_the_known_seed > 10.0, "the keys are not prepared: {under_the_known_seed}");
    assert!(under_another < 2.0, "{under_another}");
}

#[test]
fn a_seed_sets_the_hashes_of_the_process() {
    set_hash_seed(KNOWN_SEED);
    let secret = Secret::of_seed(KNOWN_SEED);
    assert_eq!(rt_integer_hash(-5, OWN_SECRET), secret.hash(-5_i64));
    assert_eq!(rt_hash_join(1, 2, OWN_SECRET), secret.hash([1_i32, 2]));
    assert_ne!(rt_integer_hash(-5, OWN_SECRET), Secret::of_seed(KNOWN_SEED + 1).hash(-5_i64));

    let again = std::panic::catch_unwind(|| set_hash_seed(KNOWN_SEED));
    assert!(again.is_err(), "the seed changed after the first hash");
}
