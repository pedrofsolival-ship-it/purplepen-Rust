//! `Pair<TFirst, TSecond>` of `Pair.cs`: two values with equality, ordering (first, then second), hashing and
//! the text `First: a, Second: b`.
//!
//! Differences from C#: a null member is an `Option` that is `None`; the ordering needs `Ord` on both types,
//! so the `NotSupportedException` of C# for types that are not comparable is a compile error here; the
//! conversions to and from `KeyValuePair` use a tuple.

use std::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::fmt;
use std::hash::{Hash, Hasher};

/// The text of a member of a [`Pair`] in [`Pair::to_text`]: the value, or `null` for `None`.
pub trait PairText {
    /// The text of the value as `ToString()` gives it, `null` for a missing value.
    fn pair_text(&self) -> String;
}

/// Implements [`PairText`] through `Display` for plain types.
macro_rules! pair_text_display {
    ($($t:ty),*) => {$(
        impl PairText for $t {
            /// The `Display` text.
            fn pair_text(&self) -> String {
                self.to_string()
            }
        }
    )*};
}
pair_text_display!(i8, i16, i32, i64, u8, u16, u32, u64, usize, isize, f32, f64, bool, char, String, &str);

impl<T: PairText> PairText for Option<T> {
    /// The text of the value, or `null`.
    fn pair_text(&self) -> String {
        match self {
            Some(value) => value.pair_text(),
            None => "null".to_string(),
        }
    }
}

impl<A: PairText, B: PairText> PairText for Pair<A, B> {
    /// The text of the pair.
    fn pair_text(&self) -> String {
        self.to_text()
    }
}

/// Two values (`Pair<TFirst, TSecond>`). `Pair::default()` is `new Pair<TFirst, TSecond>()`. The derived
/// equality, ordering and hashing compare the first member and then the second, as the C# struct does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pair<TFirst, TSecond> {
    /// The first value (`First`).
    pub first: TFirst,
    /// The second value (`Second`).
    pub second: TSecond,
}

impl<TFirst, TSecond> Pair<TFirst, TSecond> {
    /// Creates a pair (`new Pair<TFirst, TSecond>(first, second)`).
    pub fn new(first: TFirst, second: TSecond) -> Pair<TFirst, TSecond> {
        Pair { first, second }
    }

    /// Creates a pair from a key and value (`new Pair<TFirst, TSecond>(keyAndValue)`).
    pub fn from_key_value_pair(key_and_value: (TFirst, TSecond)) -> Pair<TFirst, TSecond> {
        Pair { first: key_and_value.0, second: key_and_value.1 }
    }

    /// The pair as a key and value (`ToKeyValuePair`).
    pub fn to_key_value_pair(self) -> (TFirst, TSecond) {
        (self.first, self.second)
    }
}

impl<TFirst: Ord, TSecond: Ord> Pair<TFirst, TSecond> {
    /// Compares the first members and, when they are equal, the second members (`CompareTo`): negative, zero
    /// or positive.
    pub fn compare_to(&self, other: &Pair<TFirst, TSecond>) -> i32 {
        match self.cmp(other) {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        }
    }
}

impl<TFirst: Hash, TSecond: Hash> Pair<TFirst, TSecond> {
    /// A hash code that combines the hash codes of the two members (`GetHashCode`). Equal pairs have equal
    /// hash codes; the values are not those of .NET.
    pub fn get_hash_code(&self) -> u64 {
        let mut first = DefaultHasher::new();
        self.first.hash(&mut first);
        let mut second = DefaultHasher::new();
        self.second.hash(&mut second);
        first.finish() ^ second.finish().rotate_left(1)
    }
}

impl<TFirst: PairText, TSecond: PairText> Pair<TFirst, TSecond> {
    /// The text `First: a, Second: b`, with `null` for a missing member (`ToString`).
    pub fn to_text(&self) -> String {
        format!("First: {}, Second: {}", self.first.pair_text(), self.second.pair_text())
    }
}

impl<TFirst: PairText, TSecond: PairText> fmt::Display for Pair<TFirst, TSecond> {
    /// Writes [`Pair::to_text`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_text())
    }
}

impl<TFirst, TSecond> From<(TFirst, TSecond)> for Pair<TFirst, TSecond> {
    /// The explicit conversion from `KeyValuePair`.
    fn from(key_and_value: (TFirst, TSecond)) -> Self {
        Pair::from_key_value_pair(key_and_value)
    }
}

impl<TFirst, TSecond> From<Pair<TFirst, TSecond>> for (TFirst, TSecond) {
    /// The explicit conversion to `KeyValuePair`.
    fn from(pair: Pair<TFirst, TSecond>) -> Self {
        pair.to_key_value_pair()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Creation, equality, ordering, hashing and text.
    #[test]
    fn pair_basics() {
        let p1: Pair<i32, f64> = Pair::default();
        assert_eq!((p1.first, p1.second), (0, 0.0));
        let p2 = Pair::new(42, "hello".to_string());
        assert_eq!(p2, Pair::from((42, "hello".to_string())));
        assert_ne!(p2, Pair::new(42, "world".to_string()));
        assert_eq!(p2.get_hash_code(), p2.clone().get_hash_code());
        assert!(Pair::new(1, "b").compare_to(&Pair::new(2, "a")) < 0);
        assert!(Pair::new(2, "b").compare_to(&Pair::new(2, "a")) > 0);
        assert_eq!(Pair::new(2, "a").compare_to(&Pair::new(2, "a")), 0);
        assert_eq!(Pair::new(42, "zzz").to_string(), "First: 42, Second: zzz");
        assert_eq!(Pair::new(-122, None::<String>).to_text(), "First: -122, Second: null");
        assert_eq!(Pair::new(None::<String>, 11).to_text(), "First: null, Second: 11");
        assert_eq!(Pair::new(1, 2).to_key_value_pair(), (1, 2));
    }
}
