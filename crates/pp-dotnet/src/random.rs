//! The pseudo-random generator of .NET `System.Random` created with a seed, so that the cross validation
//! chooses the same contours as the C# program, and the relay variations the same assignments. Ported in
//! phase 1, batch B (Sonnet); moved to pp-dotnet in phase 2.
//!
//! Since .NET 6, `new Random(seed)` keeps the legacy algorithm of .NET Framework and .NET 5 (a subtractive
//! generator after Knuth); only the unseeded constructor changed.

/// Largest value of the generator (`int.MaxValue`).
const MBIG: i32 = i32::MAX;
/// Seed constant of Knuth's generator.
const MSEED: i32 = 161_803_398;

/// A `System.Random` created with a seed.
#[derive(Debug, Clone)]
pub struct DotNetRandom {
    seed_array: [i32; 56],
    inext: usize,
    inextp: usize,
}

impl DotNetRandom {
    /// Creates the generator with a seed (`new Random(seed)`).
    pub fn new(seed: i32) -> DotNetRandom {
        let mut seed_array = [0i32; 56];
        let subtraction = if seed == i32::MIN { i32::MAX } else { seed.abs() };
        let mut mj = MSEED - subtraction;
        seed_array[55] = mj;
        let mut mk = 1i32;
        let mut ii = 0usize;
        for _ in 1..55 {
            ii += 21;
            if ii >= 55 {
                ii -= 55;
            }
            seed_array[ii] = mk;
            mk = mj.wrapping_sub(mk);
            if mk < 0 {
                mk = mk.wrapping_add(MBIG);
            }
            mj = seed_array[ii];
        }
        for _ in 1..5 {
            for i in 1..56 {
                let mut n = i + 30;
                if n >= 55 {
                    n -= 55;
                }
                let mut v = seed_array[i].wrapping_sub(seed_array[1 + n]);
                if v < 0 {
                    v = v.wrapping_add(MBIG);
                }
                seed_array[i] = v;
            }
        }
        DotNetRandom { seed_array, inext: 0, inextp: 21 }
    }

    /// The next raw value of the subtractive generator (`InternalSample`).
    fn internal_sample(&mut self) -> i32 {
        let mut next = self.inext + 1;
        if next >= 56 {
            next = 1;
        }
        let mut nextp = self.inextp + 1;
        if nextp >= 56 {
            nextp = 1;
        }
        let mut value = self.seed_array[next].wrapping_sub(self.seed_array[nextp]);
        if value == MBIG {
            value -= 1;
        }
        if value < 0 {
            value = value.wrapping_add(MBIG);
        }
        self.seed_array[next] = value;
        self.inext = next;
        self.inextp = nextp;
        value
    }

    /// A double from 0 (included) to 1 (excluded) (`Random.Sample`).
    fn sample(&mut self) -> f64 {
        f64::from(self.internal_sample()) * (1.0 / f64::from(MBIG))
    }

    /// A random integer from 0 to `max_value` - 1 (`Random.Next(maxValue)`); `max_value` must not be negative.
    pub fn next(&mut self, max_value: i32) -> i32 {
        (self.sample() * f64::from(max_value)) as i32
    }

    /// A random double from 0 (included) to 1 (excluded) (`Random.NextDouble`).
    pub fn next_double(&mut self) -> f64 {
        self.sample()
    }
}

#[cfg(test)]
mod tests {
    use super::DotNetRandom;

    /// Values stay in range and the same seed repeats the same sequence.
    #[test]
    fn deterministic_and_in_range() {
        let mut a = DotNetRandom::new(42);
        let mut b = DotNetRandom::new(42);
        for _ in 0..100 {
            let x = a.next(10);
            assert!((0..10).contains(&x));
            assert_eq!(x, b.next(10));
        }
        assert!((0.0..1.0).contains(&a.next_double()));
    }
}
