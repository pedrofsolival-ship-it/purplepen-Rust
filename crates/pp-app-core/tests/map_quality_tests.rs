//! `MapQualityTests.cs` (PurplePenViewModels.Tests): the map quality levels and how they are kept in the user
//! settings.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp, missing_docs)] // the literals of the C# tests

use pp_core::map_quality::{self, MapQualityLevel, anti_alias, render_scale};
use pp_core::user_settings::UserSettings;

const LEVELS: [MapQualityLevel; 5] = [
    MapQualityLevel::Minimum,
    MapQualityLevel::Low,
    MapQualityLevel::Medium,
    MapQualityLevel::High,
    MapQualityLevel::Ultra,
];

/// `LevelsGrowInQuality`.
#[test]
fn levels_grow_in_quality() {
    assert!(render_scale(MapQualityLevel::Minimum) < render_scale(MapQualityLevel::Low));
    assert!(render_scale(MapQualityLevel::Low) < render_scale(MapQualityLevel::Medium));
    assert!(render_scale(MapQualityLevel::Medium) < render_scale(MapQualityLevel::High));
    assert_eq!(render_scale(MapQualityLevel::High), 1.0);
    assert!(render_scale(MapQualityLevel::High) < render_scale(MapQualityLevel::Ultra));

    assert!(!anti_alias(MapQualityLevel::Minimum));
    assert!(!anti_alias(MapQualityLevel::Low));
    assert!(anti_alias(MapQualityLevel::Medium));
    assert!(anti_alias(MapQualityLevel::High));
    assert!(anti_alias(MapQualityLevel::Ultra));
}

/// `LevelIsKeptInSettings`.
#[test]
fn level_is_kept_in_settings() {
    for level in LEVELS {
        let mut settings = UserSettings::default();
        map_quality::to_settings(&mut settings, level);

        assert_eq!(map_quality::from_settings(&settings), level);
        assert_eq!(settings.map_high_quality, anti_alias(level));
    }
}

/// `OlderSettingsAreConverted`.
#[test]
fn older_settings_are_converted() {
    let high = UserSettings { map_high_quality: true, ..UserSettings::default() };
    let low = UserSettings { map_high_quality: false, ..UserSettings::default() };
    let invalid = UserSettings {
        map_high_quality: true,
        map_quality_level: Some("Superb".to_string()),
        ..UserSettings::default()
    };

    assert_eq!(map_quality::from_settings(&high), MapQualityLevel::High);
    assert_eq!(map_quality::from_settings(&low), MapQualityLevel::Low);
    assert_eq!(map_quality::from_settings(&invalid), MapQualityLevel::High);
}
