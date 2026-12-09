//! `VersionNumber` of `Graphics2D/VersionNumber.cs`: the current version number and the release stages.

/// The current version number. The last component encodes the stage: 110 is alpha 1, 220 is beta 2, 500 is the
/// stable release (`VersionNumber.Current`).
pub const CURRENT: &str = "4.0.0.220";
/// The base of the alpha stage (`VersionNumber.Alpha`).
pub const ALPHA: i32 = 100;
/// The base of the beta stage (`VersionNumber.Beta`).
pub const BETA: i32 = 200;
/// The base of the release candidate stage (`VersionNumber.RC`).
pub const RC: i32 = 300;
/// The stable release (`VersionNumber.Stable`).
pub const STABLE: i32 = 500;

#[cfg(test)]
mod tests {
    use super::*;

    /// The constants of the C# class, and the stage encoded in the last component of the current version.
    #[test]
    fn constants() {
        assert_eq!((ALPHA, BETA, RC, STABLE), (100, 200, 300, 500));
        assert_eq!(CURRENT, "4.0.0.220");
        let last: i32 = CURRENT.rsplit('.').next().unwrap().parse().unwrap();
        assert!((BETA..RC).contains(&last));
    }
}
