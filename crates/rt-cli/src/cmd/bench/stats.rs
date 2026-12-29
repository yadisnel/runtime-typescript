//! The statistics of a benchmark (055 FR-009): what describes its samples, and Welch's t-test, which says whether those
//! of two runs are of the same time.

/// How likely it is, at most, that equal times differ as much as a change that is told: a confidence of 95 %.
const RISK: f64 = 0.05;
/// How many quartile distances from the middle half a sample is an outlier (Tukey's fences).
const FENCE: f64 = 1.5;
/// When the continued fraction of the beta function stops: the steps, and the change of the last one.
const STEPS: u32 = 300;
const PRECISION: f64 = 1e-14;
/// What stands for a zero in that fraction (Lentz's method).
const TINY: f64 = 1e-300;

/// What describes the samples of a benchmark, in nanoseconds of one call.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    /// The mean.
    pub mean: f64,
    /// The median.
    pub median: f64,
    /// The time under which 99 of each 100 are.
    pub p99: f64,
    /// The standard deviation.
    pub deviation: f64,
    /// How many are far from the others.
    pub outliers: usize,
}

/// A count as a number. No benchmark has more samples than a `u32` holds.
fn count(samples: &[f64]) -> f64 {
    u32::try_from(samples.len()).map_or(f64::INFINITY, f64::from)
}

fn mean(samples: &[f64]) -> f64 {
    samples.iter().sum::<f64>() / count(samples)
}

/// The variance of what the samples are of; 0 for fewer than two.
fn variance(samples: &[f64]) -> f64 {
    let mean = mean(samples);
    let sum: f64 = samples.iter().map(|sample| (sample - mean).powi(2)).sum();
    if samples.len() < 2 { 0.0 } else { sum / (count(samples) - 1.0) }
}

/// The value under which `percent` of each 100 of `sorted` are, on the line between the two nearest samples.
fn percentile(sorted: &[f64], percent: usize) -> f64 {
    let place = sorted.len().saturating_sub(1) * percent;
    let (below, rest) = (place / 100, u32::try_from(place % 100).unwrap_or_default());
    let low = sorted.get(below).copied().unwrap_or_default();
    let high = sorted.get(below + 1).copied().unwrap_or(low);
    low + (high - low) * f64::from(rest) / 100.0
}

impl Stats {
    /// The statistics of some samples.
    #[must_use]
    pub fn of(samples: &[f64]) -> Self {
        let mut sorted = samples.to_vec();
        sorted.sort_by(f64::total_cmp);
        let (low, high) = (percentile(&sorted, 25), percentile(&sorted, 75));
        let reach = FENCE * (high - low);
        let is_far = |sample: &&f64| **sample < low - reach || **sample > high + reach;
        Self {
            mean: mean(samples),
            median: percentile(&sorted, 50),
            p99: percentile(&sorted, 99),
            deviation: variance(samples).sqrt(),
            outliers: sorted.iter().filter(is_far).count(),
        }
    }
}

/// How the mean of `now` differs from that of `before`, as a part of the latter; none when chance explains it.
#[must_use]
pub fn change(before: &[f64], now: &[f64]) -> Option<f64> {
    let (old, new) = (mean(before), mean(now));
    (chance(before, now) < RISK).then_some((new - old) / old)
}

/// How likely it is that samples of the same time have means at least as different as these: the two-sided p-value of
/// Welch's t-test.
fn chance(a: &[f64], b: &[f64]) -> f64 {
    if a.len() < 2 || b.len() < 2 {
        return 1.0;
    }
    let (of_a, of_b) = (variance(a) / count(a), variance(b) / count(b));
    let difference = mean(a) - mean(b);
    if of_a + of_b <= 0.0 {
        return if difference.abs() > 0.0 { 0.0 } else { 1.0 };
    }
    let squared = difference.powi(2) / (of_a + of_b);
    // The degrees of freedom, by the equation of Welch and Satterthwaite.
    let freedom = (of_a + of_b).powi(2) / (of_a.powi(2) / (count(a) - 1.0) + of_b.powi(2) / (count(b) - 1.0));
    beta(freedom / (freedom + squared), freedom / 2.0, 0.5)
}

/// The regularized incomplete beta function (Numerical Recipes, 6.4).
fn beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    let front = (log_gamma(a + b) - log_gamma(a) - log_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
    // The fraction converges fast on this side; the other one is its complement.
    if x < (a + 1.0) / (a + b + 2.0) {
        front * fraction(x, a, b) / a
    } else {
        1.0 - front * fraction(1.0 - x, b, a) / b
    }
}

fn fraction(x: f64, a: f64, b: f64) -> f64 {
    let full = |value: f64| if value.abs() < TINY { TINY } else { value };
    let mut above = 1.0;
    let mut below = 1.0 / full(1.0 - (a + b) * x / (a + 1.0));
    let mut out = below;
    for step in 1..=STEPS {
        let turn = f64::from(step);
        let even = turn * (b - turn) * x / ((a + 2.0 * turn - 1.0) * (a + 2.0 * turn));
        below = 1.0 / full(1.0 + even * below);
        above = full(1.0 + even / above);
        out *= below * above;
        let odd = -(a + turn) * (a + b + turn) * x / ((a + 2.0 * turn) * (a + 2.0 * turn + 1.0));
        below = 1.0 / full(1.0 + odd * below);
        above = full(1.0 + odd / above);
        out *= below * above;
        if (below * above - 1.0).abs() < PRECISION {
            break;
        }
    }
    out
}

/// The logarithm of the gamma function of a number above 0: Stirling's series, once the number is large enough for it.
fn log_gamma(x: f64) -> f64 {
    let (mut x, mut below) = (x, 0.0);
    while x < 10.0 {
        below += x.ln();
        x += 1.0;
    }
    let square = 1.0 / (x * x);
    let series = (1.0 / 12.0 - square * (1.0 / 360.0 - square * (1.0 / 1260.0 - square / 1680.0))) / x;
    (x - 0.5) * x.ln() - x + 0.5 * std::f64::consts::TAU.ln() + series - below
}

#[cfg(test)]
mod tests {
    use super::{Stats, beta, chance, change, log_gamma};

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9 * b.abs().max(1.0)
    }

    #[test]
    fn the_samples_are_described() {
        let stats = Stats::of(&[4.0, 1.0, 3.0, 2.0, 100.0]);
        assert!(near(stats.mean, 22.0) && near(stats.median, 3.0) && near(stats.p99, 96.16), "{stats:?}");
        assert!(near(stats.deviation, 1902.5_f64.sqrt()), "{stats:?}");
        assert_eq!(stats.outliers, 1);
        let one = Stats::of(&[7.0]);
        assert!(near(one.median, 7.0) && near(one.p99, 7.0) && near(one.deviation, 0.0));
    }

    #[test]
    fn the_functions_have_their_known_values() {
        assert!(near(log_gamma(0.5), std::f64::consts::PI.sqrt().ln()));
        assert!(near(log_gamma(5.0), 24.0_f64.ln()));
        assert!(near(beta(0.5, 2.0, 2.0), 0.5) && near(beta(0.25, 1.0, 0.5), 1.0 - 0.75_f64.sqrt()));
        // With one degree of freedom the distribution is that of Cauchy: a t of 1 leaves half of it out.
        assert!(near(beta(0.5, 0.5, 0.5), 0.5));
    }

    #[test]
    fn a_change_is_told_when_chance_does_not_explain_it() {
        let before = [10.0, 10.2, 9.8, 10.1, 9.9];
        let slower = before.map(|sample| sample * 1.5);
        assert!(change(&before, &slower).is_some_and(|change| near(change, 0.5)));
        assert_eq!(change(&before, &[10.1, 9.9, 10.0, 10.3, 9.7]), None);
        assert_eq!(change(&before, &[20.0]), None, "one sample says nothing");
        assert!(near(chance(&[1.0, 1.0], &[1.0, 1.0]), 1.0) && near(chance(&[1.0, 1.0], &[2.0, 2.0]), 0.0));
    }

    /// The t of 2.0 with 8 degrees of freedom leaves 0.080516 out (tables of the distribution of Student).
    #[test]
    fn the_test_is_that_of_welch() {
        let (a, b) = ([-2.0, -1.0, 0.0, 1.0, 2.0], [0.0, 1.0, 2.0, 3.0, 4.0]);
        assert!((chance(&a, &b) - 0.080_516).abs() < 1e-6, "{}", chance(&a, &b));
    }
}
