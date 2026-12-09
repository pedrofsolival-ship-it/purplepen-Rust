//! Port of `PurplePen-LEVE/src/PurplePen_Tests/PurplePen/PairTests.cs` (MSTest, 13 `[TestMethod]`s) against
//! `pp_core::pair::Pair`. Each test keeps the name, the order and the assertions of its C# method, except where
//! noted below.
//!
//! Ignored: `UncomparableFirst` and `UncomparableSecond`. In Rust `Pair<Unorderable, i32>` has no `Ord`, so
//! `compare_to` cannot be called on it and the `NotSupportedException` cannot happen; the code is rejected at
//! compile time instead. The bodies are empty.
//!
//! Partial ports (the C# assertion that cannot be written in Rust is left out and marked in the test):
//! - `Equals`: `p1.Equals("hi")` compares a pair with a string. A Rust `Pair` only compares with a `Pair`.
//! - `IComparable`: `comp.CompareTo("foo")` must throw `ArgumentException`. Rust has no such call; the
//!   comparisons of pairs before it are kept.
//!
//! The C# non-generic (`IComparable`) and generic (`IComparable<T>`) comparables are one type in Rust, since the
//! trait `Ord` covers both. `NongenericComparable` and `GenericComparable` run the same assertion list.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

mod common;

use common::assert_any_order;
use pp_core::pair::Pair;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// A type with equality and a hash code, but no ordering (`Unorderable`): any two are equal and the hash code is
/// 42.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Unorderable;

impl Hash for Unorderable {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_i32(42);
    }
}

/// An int that sorts odds before evens (`OddEvenComparable` and `GOddEvenComparable`). Equal when the values are
/// equal, as the C# `Equals` is `CompareTo == 0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct OddEvenComparable {
    val: i32,
}

impl OddEvenComparable {
    fn new(val: i32) -> OddEvenComparable {
        OddEvenComparable { val }
    }
}

impl Ord for OddEvenComparable {
    fn cmp(&self, other: &Self) -> Ordering {
        let (e1, e2) = (self.val, other.val);
        if (e1 & 1) == 1 && (e2 & 1) == 0 {
            Ordering::Less
        } else if (e1 & 1) == 0 && (e2 & 1) == 1 {
            Ordering::Greater
        } else {
            e1.cmp(&e2)
        }
    }
}

impl PartialOrd for OddEvenComparable {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

// C#: PairTests.Creation
#[test]
fn creation() {
    let p1: Pair<i32, f64> = Pair::default();

    assert_eq!(0, p1.first);
    assert_eq!(0.0, p1.second);

    let p2 = Pair::new(42, "hello".to_string());

    assert_eq!(42, p2.first);
    assert_eq!("hello", p2.second);

    // C# Pair<string,object>() has null members: Option is None.
    let p3: Pair<Option<String>, Option<String>> = Pair::default();

    assert!(p3.first.is_none());
    assert!(p3.second.is_none());

    let o = Rc::new("object".to_string());
    let p4 = Pair::new(Pair::new("foo".to_string(), 12), Rc::clone(&o));
    let p5 = p4.first.clone();

    assert_eq!("foo", p5.first);
    assert_eq!(12, p5.second);
    assert!(Rc::ptr_eq(&o, &p4.second));
}

// C#: PairTests.Equals
#[test]
fn equals() {
    let p1 = Pair::new(42, Some("zzz".to_string()));
    let p2 = Pair::new(53, Some("zzz".to_string()));
    let p3 = Pair::new(42, Some("zzzz".to_string()));
    let p4 = Pair::new(42, Some("zzz".to_string()));
    let p5 = Pair::new(122, Some("yyy".to_string()));
    let p6: Pair<i32, Option<String>> = Pair::new(122, None);
    let p7: Pair<i32, Option<String>> = Pair::new(122, None);

    let f = p1.eq(&p2);
    assert!(!f);
    let f = p1.eq(&p3);
    assert!(!f);
    let f = p1.eq(&p4);
    assert!(f);
    let f = p1.eq(&p5);
    assert!(!f);
    // C#: p1.Equals("hi") is left out, a Pair only compares with a Pair (compile-time in Rust).
    let f = p6.eq(&p7);
    assert!(f);
    let f = p1 == p2;
    assert!(!f);
    let f = p1 == p3;
    assert!(!f);
    let f = p1 == p4;
    assert!(f);
    let f = p1 == p5;
    assert!(!f);
    let f = p6 == p7;
    assert!(f);
    let f = p1 != p2;
    assert!(f);
    let f = p1 != p3;
    assert!(f);
    let f = p1 != p4;
    assert!(!f);
    let f = p1 != p5;
    assert!(f);
    let f = p6 != p7;
    assert!(!f);
}

// C#: PairTests.HashCode
#[test]
fn hash_code() {
    let p1 = Pair::new(42, Some("zzz".to_string()));
    let p2 = Pair::new(53, Some("zzz".to_string()));
    let p3 = Pair::new(42, Some("zzzz".to_string()));
    let p4 = Pair::new(42, Some("zzz".to_string()));
    let p5 = Pair::new(122, Some("yyy".to_string()));
    let p6: Pair<i32, Option<String>> = Pair::new(122, None);
    let p7: Pair<i32, Option<String>> = Pair::new(122, None);

    let h1 = p1.get_hash_code();
    let h2 = p2.get_hash_code();
    let h3 = p3.get_hash_code();
    let h4 = p4.get_hash_code();
    let h5 = p5.get_hash_code();
    let h6 = p6.get_hash_code();
    let h7 = p7.get_hash_code();

    let f = h1 == h2;
    assert!(!f);
    let f = h1 == h3;
    assert!(!f);
    let f = h1 == h4;
    assert!(f);
    let f = h1 == h5;
    assert!(!f);
    let f = h6 == h7;
    assert!(f);
}

// C#: PairTests.Stringize
#[test]
fn stringize() {
    let p1 = Pair::new(42, "zzz".to_string());
    let p2 = Pair::new(0, "hello".to_string());
    let p3: Pair<i32, Option<String>> = Pair::new(-122, None);
    let p4: Pair<Option<String>, i32> = Pair::new(None, 11);

    assert_eq!("First: 42, Second: zzz", p1.to_string());
    assert_eq!("First: 0, Second: hello", p2.to_string());
    assert_eq!("First: -122, Second: null", p3.to_string());
    assert_eq!("First: null, Second: 11", p4.to_string());
}

// C#: PairTests.UncomparableFirst
#[test]
#[ignore = "compile-time in Rust: no Ord"]
fn uncomparable_first() {}

// C#: PairTests.UncomparableSecond
#[test]
#[ignore = "compile-time in Rust: no Ord"]
fn uncomparable_second() {}

// C#: PairTests.EqualUncomparable
#[test]
fn equal_uncomparable() {
    let pair1 = Pair::new(Unorderable, "hello".to_string());
    let pair2 = Pair::new(Unorderable, "world".to_string());
    let pair3 = Pair::new(Unorderable, "hello".to_string());
    assert!(pair1 != pair2);
    assert!(pair1 == pair3);

    assert!(pair1.get_hash_code() != pair2.get_hash_code());
    assert!(pair1.get_hash_code() == pair3.get_hash_code());
}

/// The assertions of `PairTests.NongenericComparable` and `PairTests.GenericComparable`, which differ only in the
/// comparable type in C#.
fn assert_odd_even_pair_comparisons() {
    let pair1 = Pair::new(4, OddEvenComparable::new(7));
    let pair2 = Pair::new(7, OddEvenComparable::new(3));
    assert!(pair1.compare_to(&pair2) < 0);
    assert!(pair1 != pair2);
    assert_ne!(pair1.get_hash_code(), pair2.get_hash_code());

    let pair1 = Pair::new(4, OddEvenComparable::new(7));
    let pair2 = Pair::new(4, OddEvenComparable::new(2));
    assert!(pair1.compare_to(&pair2) < 0);
    assert!(pair1 != pair2);
    assert_ne!(pair1.get_hash_code(), pair2.get_hash_code());

    let pair1 = Pair::new(4, OddEvenComparable::new(7));
    let pair2 = Pair::new(4, OddEvenComparable::new(7));
    assert!(pair1.compare_to(&pair2) == 0);
    assert!(pair1 == pair2);
    assert_eq!(pair1.get_hash_code(), pair2.get_hash_code());

    let pair1 = Pair::new(7, OddEvenComparable::new(7));
    let pair2 = Pair::new(4, OddEvenComparable::new(2));
    assert!(pair1.compare_to(&pair2) > 0);
    assert!(pair1 != pair2);
    assert_ne!(pair1.get_hash_code(), pair2.get_hash_code());

    let pair1 = Pair::new(0, OddEvenComparable::new(8));
    let pair2 = Pair::new(0, OddEvenComparable::new(2));
    assert!(pair1.compare_to(&pair2) > 0);
    assert!(pair1 != pair2);
    assert_ne!(pair1.get_hash_code(), pair2.get_hash_code());

    let pair3 = Pair::new(OddEvenComparable::new(7), 4);
    let pair4 = Pair::new(OddEvenComparable::new(3), 7);
    assert!(pair3.compare_to(&pair4) > 0);
    assert!(pair3 != pair4);
    assert_ne!(pair3.get_hash_code(), pair4.get_hash_code());

    let pair3 = Pair::new(OddEvenComparable::new(7), 4);
    let pair4 = Pair::new(OddEvenComparable::new(2), 4);
    assert!(pair3.compare_to(&pair4) < 0);
    assert!(pair3 != pair4);
    assert_ne!(pair3.get_hash_code(), pair4.get_hash_code());

    let pair3 = Pair::new(OddEvenComparable::new(7), 4);
    let pair4 = Pair::new(OddEvenComparable::new(7), 4);
    assert!(pair3.compare_to(&pair4) == 0);
    assert!(pair3 == pair4);
    assert_eq!(pair3.get_hash_code(), pair4.get_hash_code());

    let pair3 = Pair::new(OddEvenComparable::new(2), 7);
    let pair4 = Pair::new(OddEvenComparable::new(7), 4);
    assert!(pair3.compare_to(&pair4) > 0);
    assert!(pair3 != pair4);
    assert_ne!(pair3.get_hash_code(), pair4.get_hash_code());

    let pair3 = Pair::new(OddEvenComparable::new(8), 0);
    let pair4 = Pair::new(OddEvenComparable::new(2), 0);
    assert!(pair3.compare_to(&pair4) > 0);
    assert!(pair3 != pair4);
    assert_ne!(pair3.get_hash_code(), pair4.get_hash_code());

    let pair3 = Pair::new(OddEvenComparable::new(2), 4);
    let pair4 = Pair::new(OddEvenComparable::new(2), 3);
    assert!(pair3.compare_to(&pair4) > 0);
    assert!(pair3 != pair4);
    assert_ne!(pair3.get_hash_code(), pair4.get_hash_code());
}

// C#: PairTests.NongenericComparable
#[test]
fn nongeneric_comparable() {
    assert_odd_even_pair_comparisons();
}

// C#: PairTests.GenericComparable
#[test]
fn generic_comparable() {
    assert_odd_even_pair_comparisons();
}

// C#: PairTests.DictionaryKey
#[test]
fn dictionary_key() {
    let mut dict1: HashMap<Pair<String, i32>, String> = HashMap::new();

    dict1.insert(Pair::new("foo".to_string(), 12), "hello".to_string());
    dict1.insert(Pair::new("zebra".to_string(), 1), "long".to_string());
    dict1.insert(Pair::new("zebra".to_string(), 17), "strange".to_string());
    dict1.insert(Pair::new("zzz".to_string(), 14), "trip".to_string());
    dict1.insert(Pair::new("foo".to_string(), 16), "goodbye".to_string());
    dict1.insert(Pair::new("foo".to_string(), 12), "another".to_string());

    let s_array: Vec<String> =
        ["another", "goodbye", "long", "strange", "trip"].iter().map(|s| s.to_string()).collect();

    assert_eq!(5, dict1.len());
    assert_any_order(dict1.values().cloned().collect(), s_array);
}

// C#: PairTests.IComparable
#[test]
fn i_comparable() {
    // C#: the last check, comp.CompareTo("foo") throws ArgumentException, is left out (compile-time in Rust).
    let pair1 = Pair::new(4, OddEvenComparable::new(7));
    let pair2 = Pair::new(7, OddEvenComparable::new(3));
    assert!(pair1.compare_to(&pair2) < 0);

    let pair1 = Pair::new(4, OddEvenComparable::new(7));
    let pair2 = Pair::new(4, OddEvenComparable::new(2));
    assert!(pair1.compare_to(&pair2) < 0);

    let pair1 = Pair::new(4, OddEvenComparable::new(7));
    let pair2 = Pair::new(4, OddEvenComparable::new(7));
    assert!(pair1.compare_to(&pair2) == 0);

    let pair1 = Pair::new(7, OddEvenComparable::new(7));
    let pair2 = Pair::new(4, OddEvenComparable::new(2));
    assert!(pair1.compare_to(&pair2) > 0);
}

// C#: PairTests.FromKeyValuePair
#[test]
fn from_key_value_pair() {
    let kvp1: (i32, String) = (-13, "hello".to_string());
    let p1 = Pair::from(kvp1.clone());
    assert_eq!(-13, p1.first);
    assert_eq!("hello", p1.second);
    let q1 = Pair::from_key_value_pair(kvp1);
    assert_eq!(-13, q1.first);
    assert_eq!("hello", q1.second);

    // C# KeyValuePair<string, object>() has null members.
    let kvp2: (Option<String>, Option<String>) = (None, None);
    let p2 = Pair::from(kvp2.clone());
    assert!(p2.first.is_none());
    assert!(p2.second.is_none());
    let q2 = Pair::from_key_value_pair(kvp2);
    assert!(q2.first.is_none());
    assert!(q2.second.is_none());

    let x = Rc::new("hashtable".to_string());
    let kvp3 = (Rc::clone(&x), 6.7);
    let p3 = Pair::from(kvp3.clone());
    assert!(Rc::ptr_eq(&x, &p3.first));
    assert_eq!(6.7, p3.second);
    let q3 = Pair::from_key_value_pair(kvp3);
    assert!(Rc::ptr_eq(&x, &q3.first));
    assert_eq!(6.7, q3.second);
}

// C#: PairTests.ToKeyValuePair
#[test]
fn to_key_value_pair() {
    let p1 = Pair::new(-13, "hello".to_string());
    let kvp1: (i32, String) = p1.clone().into();
    assert_eq!(-13, kvp1.0);
    assert_eq!("hello", kvp1.1);
    let kv1 = p1.to_key_value_pair();
    assert_eq!(-13, kv1.0);
    assert_eq!("hello", kv1.1);

    let p2: Pair<Option<String>, Option<String>> = Pair::default();
    let kvp2: (Option<String>, Option<String>) = p2.clone().into();
    assert!(kvp2.0.is_none());
    assert!(kvp2.1.is_none());
    let kv2 = p2.to_key_value_pair();
    assert!(kv2.0.is_none());
    assert!(kv2.1.is_none());

    let x = Rc::new("hashtable".to_string());
    let p3 = Pair::new(Rc::clone(&x), 6.7);
    let kvp3: (Rc<String>, f64) = p3.clone().into();
    assert!(Rc::ptr_eq(&x, &kvp3.0));
    assert_eq!(6.7, kvp3.1);
    let kv3 = p3.to_key_value_pair();
    assert!(Rc::ptr_eq(&x, &kv3.0));
    assert_eq!(6.7, kv3.1);
}
