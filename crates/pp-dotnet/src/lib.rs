//! Reproductions of .NET behaviour that Purple Pen results depend on, shared by the Rust crates.
//!
//! - [`random`]: the seeded `System.Random` (cross validation of the terrain model, relay variations).
//! - [`xml_convert`]: `XmlConvert.ToString` and `ToSingle`, `ToDouble`, `ToInt32`, `ToBoolean`.
//! - [`round_trip`]: the "R" number format (shortest round-trip digits, `E` notation for extreme values).
//! - [`fixed_point`]: the "F" number format with the invariant culture.
//! - [`custom_format`]: custom number formats such as `0.##` and `0.00`.
//! - [`culture`]: region metric system and the culture dependent string comparison, with explicit culture.
//! - [`dictionary`]: a map that enumerates in the order of a .NET `Dictionary`.
//! - [`error`]: the .NET exceptions raised by the above (`FormatException`, `OverflowException`).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod culture;
pub mod custom_format;
pub mod dictionary;
pub mod error;
pub mod fixed_point;
pub mod random;
pub mod round_trip;
pub mod xml_convert;
