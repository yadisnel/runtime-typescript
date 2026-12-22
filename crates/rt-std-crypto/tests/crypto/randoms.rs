//! Random values.

use std::cell::Cell;
use std::io;
use std::time::Duration;

use rt_random::Source;
use rt_std_crypto::Error;
use rt_std_crypto::random::Pool;

thread_local! {
    /// The calls to the source of a test, and the bytes it gave.
    static ASKED: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

/// A source whose bytes count up from 0, and that counts its calls.
fn counter() -> Source {
    ASKED.set((0, 0));
    Source::from_call(|out| {
        let (calls, given) = ASKED.get();
        for (at, byte) in out.iter_mut().enumerate() {
            *byte = u8::try_from((given + at) % 251).expect("below 251");
        }
        ASKED.set((calls + 1, given + out.len()));
        Ok(out.len())
    })
}

#[test]
fn the_kernel_is_asked_once_for_many_values_and_none_comes_twice() {
    let mut pool = Pool::over(counter());
    let mut seen = Vec::new();
    for _ in 0..256 {
        seen.extend(pool.bytes(16).expect("bytes"));
    }
    assert_eq!(ASKED.get(), (1, 4096));
    let mut expected: Vec<u8> = (0..4096_usize).map(|at| u8::try_from(at % 251).expect("below 251")).collect();
    seen.sort_unstable();
    expected.sort_unstable();
    assert_eq!(seen, expected, "each byte of the buffer once");
    pool.bytes(1).expect("a byte");
    assert_eq!(ASKED.get(), (2, 8192));
    // More than is left fills the buffer again, and more than the buffer goes to the kernel.
    assert_eq!(pool.bytes(4096).map(|out| out.len()), Ok(4096));
    assert_eq!(ASKED.get(), (3, 12_288));
    assert_eq!(pool.bytes(4097).map(|out| out.len()), Ok(4097));
    assert_eq!(ASKED.get(), (4, 16_385));
    assert_eq!(pool.bytes(0), Ok(Vec::new()));
    assert_eq!(pool.bytes((64 << 20) + 1).unwrap_err().code(), "ERR_CRYPTO_INPUT");
    assert_eq!(format!("{pool:?}"), "Pool { left: 0, .. }");
}

#[test]
fn a_failure_of_the_kernel_is_an_error_until_it_works() {
    thread_local!(static WORKS: Cell<bool> = const { Cell::new(false) });
    let mut pool = Pool::over(Source::from_call(|out| {
        if WORKS.get() { Ok(out.len()) } else { Err(io::ErrorKind::PermissionDenied.into()) }
    }));
    assert_eq!(pool.bytes(1), Err(Error::Random));
    assert_eq!(pool.bytes(5000), Err(Error::Random));
    assert_eq!(pool.int(0, 10), Err(Error::Random));
    assert_eq!(pool.token(32), Err(Error::Random));
    assert_eq!(pool.uuid_v4(), Err(Error::Random));
    assert_eq!(pool.uuid_v7(Duration::ZERO), Err(Error::Random));
    WORKS.set(true);
    assert_eq!(pool.bytes(1), Ok(vec![0]));
}

#[test]
fn numbers_cover_their_range_evenly() {
    let mut pool = Pool::default();
    let mut counts = [0_u32; 7];
    for _ in 0..70_000 {
        let number = pool.int(-3, 4).expect("a number");
        counts[usize::try_from(number + 3).expect("from -3")] += 1;
    }
    // Ten thousand of each, with a deviation of 93.
    assert!(counts.iter().all(|count| count.abs_diff(10_000) < 700), "{counts:?}");
    assert_eq!(pool.int(5, 6), Ok(5));
    for _ in 0..100 {
        assert!(pool.int(i64::MIN, i64::MAX).expect("a number") < i64::MAX);
    }
    for (min, max) in [(5, 5), (6, 5), (i64::MAX, i64::MIN)] {
        assert_eq!(pool.int(min, max).unwrap_err().code(), "ERR_CRYPTO_INPUT");
    }
}

#[test]
fn the_biased_draws_are_thrown_away() {
    // With 3·2^62 numbers, a quarter of the draws would repeat a number: zero is one of them, and the pool ends.
    let mut pool = Pool::over(Source::from_call(|out| {
        let (calls, given) = ASKED.get();
        out.fill(u8::from(calls > 0));
        ASKED.set((calls + 1, given));
        Ok(out.len())
    }));
    ASKED.set((0, 0));
    let first = i64::from_be_bytes([1; 8]);
    let (range, expected) = (3_u128 << 62, (u128::from(first.cast_unsigned()) * (3 << 62)) >> 64);
    let min = i64::MIN;
    let max = min.wrapping_add_unsigned(u64::try_from(range).expect("under 2^64"));
    let number = pool.int(min, max).expect("a number");
    assert_eq!(number, min.wrapping_add_unsigned(u64::try_from(expected).expect("under 2^64")));
    assert_eq!(ASKED.get().0, 2, "the zeros of the first buffer are no number");
}

#[test]
fn tokens_and_uuids_have_their_form() {
    let mut pool = Pool::new();
    let token = pool.token(32).expect("a token");
    assert!(token.len() == 43 && token.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte)));
    assert_eq!(pool.token(0).unwrap_err().code(), "ERR_CRYPTO_INPUT");
    for _ in 0..200 {
        let uuid = pool.uuid_v4().expect("a UUID");
        let parts: Vec<usize> = uuid.split('-').map(str::len).collect();
        assert_eq!(parts, [8, 4, 4, 4, 12]);
        assert!(uuid[14..].starts_with('4') && uuid[19..].starts_with(['8', '9', 'a', 'b']), "{uuid}");
    }
}

#[test]
fn uuids_of_version_7_are_in_order() {
    // The time of the example of RFC 9562, appendix A.6, with half a millisecond more.
    let now = Duration::new(1_645_557_742, 500_000);
    let mut pool = Pool::new();
    let first = pool.uuid_v7(now).expect("a UUID");
    assert!(first.starts_with("017f22e2-79b0-7800-"), "{first}");
    let mut last = first;
    // The same time, one before it, and one that ends the fraction of its millisecond.
    let end = Duration::new(1_645_557_742, 999_999);
    for time in std::iter::repeat_n(now, 100).chain([Duration::ZERO, end, end, end + Duration::from_nanos(1)]) {
        let next = pool.uuid_v7(time).expect("a UUID");
        assert!(next > last && next[14..].starts_with('7') && next[19..].starts_with(['8', '9', 'a', 'b']), "{next}");
        last = next;
    }
    assert!(last.starts_with("017f22e2-79b1-7001-"), "{last}");
    assert!(pool.uuid_v7(Duration::MAX).is_ok());
}
