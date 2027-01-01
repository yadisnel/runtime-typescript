//! The product of long integers and their change of base, both by halves: with a pass over all the places for each one, an
//! integer of a million bits would hold a core for seconds. The places go from the least significant one.

/// With so many places or fewer, a pass for each one is faster than the halves.
const FEW: usize = 32;

/// A base of 2 to 2^32.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Base(u64);

impl Base {
    /// That of the limbs.
    pub(crate) const LIMBS: Self = Self(1 << 32);

    pub(crate) fn new(base: u32) -> Self {
        Self(u64::from(base))
    }

    /// The place that `value` leaves, and what it carries to the next one.
    #[inline]
    fn carried(self, value: u64) -> (u32, u64) {
        if self == Self::LIMBS {
            (value as u32, value >> 32)
        } else {
            ((value % self.0) as u32, value / self.0)
        }
    }

    /// The product of `a` and `b`, which has as many places as both.
    pub(crate) fn product(self, a: &[u32], b: &[u32]) -> Vec<u32> {
        let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
        if short.len() <= FEW {
            return self.product_of_few(long, short);
        }
        let half = long.len().div_ceil(2);
        if short.len() <= half {
            return self.product_by_parts(long, short);
        }
        let ((a_low, a_high), (b_low, b_high)) = (long.split_at(half), short.split_at(half));
        let (low, high) = (self.product(a_low, b_low), self.product(a_high, b_high));
        // (a_low + a_high) (b_low + b_high) has both of them and the two products that are left.
        let mut middle = self.product(&self.sum(a_low, a_high), &self.sum(b_low, b_high));
        self.take(&mut middle, &low);
        self.take(&mut middle, &high);
        let mut out = low;
        out.extend(high);
        self.add(&mut out[half..], &middle);
        out
    }

    fn product_of_few(self, long: &[u32], short: &[u32]) -> Vec<u32> {
        let mut out = vec![0; long.len() + short.len()];
        for (at, &x) in short.iter().enumerate() {
            let mut carry = 0;
            for (place, &y) in out[at..].iter_mut().zip(long) {
                (*place, carry) =
                    self.carried(u64::from(x) * u64::from(y) + u64::from(*place) + carry);
            }
            out[at + long.len()] = carry as u32;
        }
        out
    }

    /// The product of a number and another one with half of its places or fewer.
    fn product_by_parts(self, long: &[u32], short: &[u32]) -> Vec<u32> {
        let mut out = vec![0; long.len() + short.len()];
        for (index, part) in long.chunks(short.len()).enumerate() {
            self.add(&mut out[index * short.len()..], &self.product(part, short));
        }
        out
    }

    fn sum(self, a: &[u32], b: &[u32]) -> Vec<u32> {
        let mut out = a.to_vec();
        out.resize(a.len().max(b.len()) + 1, 0);
        self.add(&mut out, b);
        out
    }

    /// Adds `other` to `to`, which has places for the sum.
    fn add(self, to: &mut [u32], other: &[u32]) {
        let mut carry = 0;
        for (at, place) in to.iter_mut().enumerate() {
            if at >= other.len() && carry == 0 {
                return;
            }
            let value = u64::from(*place) + u64::from(other.get(at).copied().unwrap_or(0)) + carry;
            (*place, carry) =
                if value < self.0 { (value as u32, 0) } else { ((value - self.0) as u32, 1) };
        }
    }

    /// Takes `other` from `from`, which is not less.
    fn take(self, from: &mut [u32], other: &[u32]) {
        let mut borrow = 0;
        for (at, place) in from.iter_mut().enumerate() {
            if at >= other.len() && borrow == 0 {
                return;
            }
            let (value, taken) =
                (u64::from(*place), u64::from(other.get(at).copied().unwrap_or(0)) + borrow);
            (*place, borrow) = if value >= taken {
                ((value - taken) as u32, 0)
            } else {
                ((value + self.0 - taken) as u32, 1)
            };
        }
    }

    /// The places of `number`, which are of this base, in the base `to`. The last ones may be 0.
    pub(crate) fn places_in(self, to: Self, number: &[u32]) -> Vec<u32> {
        let mut powers = Vec::new();
        if number.len() > FEW {
            let mut first = vec![0; FEW];
            first.push(1);
            powers.push(self.places_of_few(to, &first));
        }
        while FEW << powers.len() < number.len() {
            let last = &powers[powers.len() - 1];
            let mut next = to.product(last, last);
            trim(&mut next);
            powers.push(next);
        }
        self.by_halves(to, number, &powers)
    }

    /// The same with `powers`, which has this base raised to [`FEW`], and then the square of each one.
    fn by_halves(self, to: Self, number: &[u32], powers: &[Vec<u32>]) -> Vec<u32> {
        let Some((power, smaller)) = powers.split_last() else {
            return self.places_of_few(to, number);
        };
        let half = FEW << smaller.len();
        if number.len() <= half {
            return self.by_halves(to, number, smaller);
        }
        let (low, high) = number.split_at(half);
        let mut out = to.product(&self.by_halves(to, high, smaller), power);
        out.push(0);
        let mut low = self.by_halves(to, low, smaller);
        trim(&mut low);
        out.resize(out.len().max(low.len() + 1), 0);
        to.add(&mut out, &low);
        trim(&mut out);
        out
    }

    fn places_of_few(self, to: Self, number: &[u32]) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        for &digit in number.iter().rev() {
            let mut carry = u64::from(digit);
            for place in &mut out {
                (*place, carry) = to.carried(u64::from(*place) * self.0 + carry);
            }
            while carry > 0 {
                let (place, rest) = to.carried(carry);
                out.push(place);
                carry = rest;
            }
        }
        out
    }
}

/// Takes the zeros of the most significant places.
pub(crate) fn trim(places: &mut Vec<u32>) {
    while places.last() == Some(&0) {
        places.pop();
    }
}
