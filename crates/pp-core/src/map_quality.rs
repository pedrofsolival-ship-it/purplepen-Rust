//! `MapQuality.cs` (phase 5, batch 5.2a): the quality levels of the map display and how a level is kept in the
//! user settings.

use crate::user_settings::UserSettings;

/// The quality levels of the map display, from the lowest to the highest (`MapQualityLevel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MapQualityLevel {
    /// Fastest and lightest: 35 % of the screen's resolution, no anti-aliasing.
    Minimum = 0,
    /// Half the screen's resolution, no anti-aliasing.
    Low = 1,
    /// 75 % of the screen's resolution, with anti-aliasing.
    Medium = 2,
    /// The screen's full resolution, with anti-aliasing. The default.
    High = 3,
    /// 1.5 times the screen's resolution (drawn larger, then reduced), with anti-aliasing. The slowest.
    Ultra = 4,
}

impl MapQualityLevel {
    /// All the levels, by value.
    const ALL: [MapQualityLevel; 5] = [
        MapQualityLevel::Minimum,
        MapQualityLevel::Low,
        MapQualityLevel::Medium,
        MapQualityLevel::High,
        MapQualityLevel::Ultra,
    ];

    /// The name of the level (`ToString()`).
    pub fn name(self) -> &'static str {
        match self {
            MapQualityLevel::Minimum => "Minimum",
            MapQualityLevel::Low => "Low",
            MapQualityLevel::Medium => "Medium",
            MapQualityLevel::High => "High",
            MapQualityLevel::Ultra => "Ultra",
        }
    }

    /// The level of a value, if it is defined (`Enum.IsDefined`).
    fn from_value(value: i64) -> Option<MapQualityLevel> {
        MapQualityLevel::ALL.into_iter().find(|l| *l as i64 == value)
    }

    /// `Enum.TryParse` followed by `Enum.IsDefined`: a name (case-sensitive) or an integer, with surrounding white
    /// space, or a comma-separated list of them whose values are combined with a bitwise or; the result must be a
    /// defined level.
    fn try_parse_defined(text: &str) -> Option<MapQualityLevel> {
        let mut value: i64 = 0;
        for part in text.split(',') {
            let part = part.trim();
            let part_value = match MapQualityLevel::ALL.into_iter().find(|l| l.name() == part) {
                Some(level) => level as i64,
                None => part.parse::<i64>().ok()?,
            };
            value |= part_value;
        }
        MapQualityLevel::from_value(value)
    }
}

/// The level used when nothing has been chosen (`MapQuality.Default`).
pub const DEFAULT: MapQualityLevel = MapQualityLevel::High;

/// Whether the map is anti-aliased (drawn with smooth edges) at a level (`MapQuality.AntiAlias`).
pub fn anti_alias(level: MapQualityLevel) -> bool {
    level >= MapQualityLevel::Medium
}

/// The resolution the map is drawn at, as a fraction of the screen's pixels (`MapQuality.RenderScale`).
pub fn render_scale(level: MapQualityLevel) -> f64 {
    match level {
        MapQualityLevel::Minimum => 0.35,
        MapQualityLevel::Low => 0.5,
        MapQualityLevel::Medium => 0.75,
        MapQualityLevel::Ultra => 1.5,
        MapQualityLevel::High => 1.0,
    }
}

/// The level chosen in the user settings (`MapQuality.FromSettings`). Settings saved by older versions only have a
/// high or low choice; low there means smooth edges off, which is the low level.
pub fn from_settings(settings: &UserSettings) -> MapQualityLevel {
    if let Some(level) =
        settings.map_quality_level.as_deref().filter(|s| !s.is_empty()).and_then(MapQualityLevel::try_parse_defined)
    {
        return level;
    }
    if settings.map_high_quality { DEFAULT } else { MapQualityLevel::Low }
}

/// Stores a level in the user settings; the caller saves the settings (`MapQuality.ToSettings`).
pub fn to_settings(settings: &mut UserSettings, level: MapQualityLevel) {
    settings.map_quality_level = Some(level.name().to_string());
    settings.map_high_quality = anti_alias(level); // kept for older versions of the program.
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The levels read back from the settings, including the old high/low setting and the .NET enum parsing.
    #[test]
    fn settings_round_trip() {
        let mut settings = UserSettings::default();
        assert_eq!(from_settings(&settings), MapQualityLevel::High);
        settings.map_high_quality = false;
        assert_eq!(from_settings(&settings), MapQualityLevel::Low);
        to_settings(&mut settings, MapQualityLevel::Ultra);
        assert_eq!(settings.map_quality_level.as_deref(), Some("Ultra"));
        assert!(settings.map_high_quality);
        assert_eq!(from_settings(&settings), MapQualityLevel::Ultra);
        settings.map_quality_level = Some(" 2 ".to_string());
        assert_eq!(from_settings(&settings), MapQualityLevel::Medium);
        settings.map_quality_level = Some("Low, Medium".to_string());
        assert_eq!(from_settings(&settings), MapQualityLevel::High);
        settings.map_quality_level = Some("7".to_string());
        assert_eq!(from_settings(&settings), MapQualityLevel::High);
        assert_eq!(render_scale(MapQualityLevel::Minimum), 0.35);
        assert!(!anti_alias(MapQualityLevel::Low));
    }
}
