//! `UserSettings.cs` (phase 5, batch 5.2a): the settings of the user, kept in a JSON file.
//!
//! The C# class is serialized by `System.Text.Json` (fields included, indented). The port writes the same text:
//! the fields in declaration order, two spaces of indentation, the line breaks of the platform (`\r\n` on
//! Windows, as `JsonSerializerOptions.NewLine` in .NET 9 and later), the escaping of the default
//! `JavaScriptEncoder` (non-ASCII characters and `"&'+<>\` as `\uXXXX` or `\"`, `\\`), floats in the shortest
//! round-trip form and the client id as a lowercase GUID. Reading accepts what `System.Text.Json` accepts for
//! these fields (names are case-sensitive, unknown names are ignored, a missing field keeps its default); a file
//! that cannot be read gives the default settings, as in C#.
//!
//! `UserSettings.Current` is a process-wide value guarded by a mutex ([`UserSettings::with_current`],
//! [`UserSettings::current`]); `Initialize` may be called again (the tests of several binaries each initialize
//! their own file), where the C# only asserts in debug builds.

use pp_dotnet::round_trip::format_f32;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The settings of the user (`UserSettings`). To add new settings, add a field with its default value in
/// [`Default`], and write and read it in [`UserSettings::to_json`] and [`UserSettings::from_json`].
#[derive(Debug, Clone, PartialEq)]
pub struct UserSettings {
    /// The language of the user interface (`UILanguage`).
    pub ui_language: Option<String>,
    /// "Light", "Dark" or "System" (follow the operating system) (`ThemeMode`).
    pub theme_mode: Option<String>,
    /// The last event file loaded (`LastLoadedFile`).
    pub last_loaded_file: Option<String>,
    /// The intensity of the map (`MapIntensity`).
    pub map_intensity: f32,
    /// Older setting; see [`UserSettings::map_quality_level`] (`MapHighQuality`).
    pub map_high_quality: bool,
    /// "Minimum", "Low", "Medium", "High" or "Ultra"; `None` if never chosen (`MapQualityLevel`, see
    /// [`crate::map_quality`]).
    pub map_quality_level: Option<String>,
    /// Show the pop-up information of the map (`ShowPopupInfo`).
    pub show_popup_info: bool,
    /// The anonymous id of this installation (`ClientId`), as 16 bytes of a GUID in the .NET byte order.
    pub client_id: [u8; 16],
    /// If false, no anonymous usage statistics are sent when the program starts (`SendStatistics`).
    pub send_statistics: bool,
    /// Show all controls (`ViewAllControls`).
    pub view_all_controls: bool,
    /// Show the print area (`ShowPrintArea`).
    pub show_print_area: bool,
    /// The default description language of new events (`DefaultDescriptionLanguage`).
    pub default_description_language: Option<String>,
    /// The map standard of new events (`NewEventMapStandard`).
    pub new_event_map_standard: Option<String>,
    /// The description standard of new events (`NewEventDescriptionStandard`).
    pub new_event_description_standard: Option<String>,
    /// The settings of the Livelox publication (`LiveloxSettings`).
    pub livelox_settings: Option<String>,
    /// Unix time in seconds of the last automatic check for updates; 0 = never (`LastUpdateCheck`).
    pub last_update_check: i64,
}

impl Default for UserSettings {
    /// The initial values of the C# fields; the client id is a new random GUID (`Guid.NewGuid()`).
    fn default() -> UserSettings {
        UserSettings {
            ui_language: None,
            theme_mode: Some("System".to_string()),
            last_loaded_file: None,
            map_intensity: 0.7,
            map_high_quality: true,
            map_quality_level: None,
            show_popup_info: true,
            client_id: new_guid(),
            send_statistics: true,
            view_all_controls: false,
            show_print_area: true,
            default_description_language: None,
            new_event_map_standard: Some("2017".to_string()),
            new_event_description_standard: Some("2018".to_string()),
            livelox_settings: None,
            last_update_check: 0,
        }
    }
}

/// The settings of the process (`UserSettings.Current`) and the path given to `Initialize` (`SettingsPath`).
static CURRENT: Mutex<Option<(UserSettings, Option<PathBuf>)>> = Mutex::new(None);

/// A new random GUID (version 4), as the bytes of `Guid.NewGuid()`; all zero if the random source fails.
fn new_guid() -> [u8; 16] {
    let mut bytes = [0u8; 16];
    if getrandom::getrandom(&mut bytes).is_ok() {
        // Version 4 and the RFC 4122 variant, in the .NET byte order (the version is in the high byte of the
        // third group, stored little-endian at index 7).
        bytes[7] = (bytes[7] & 0x0F) | 0x40;
        bytes[8] = (bytes[8] & 0x3F) | 0x80;
    }
    bytes
}

/// A GUID as text in the "D" format (`Guid.ToString()`): the first three groups are little-endian.
fn guid_to_string(b: &[u8; 16]) -> String {
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[3], b[2], b[1], b[0], b[5], b[4], b[7], b[6], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

/// Parses a GUID in the "D" format (or the "N" format, braces and parentheses allowed, as `Guid.Parse`).
fn parse_guid(text: &str) -> Option<[u8; 16]> {
    let t = text.trim();
    let t = t.strip_prefix('{').and_then(|s| s.strip_suffix('}')).unwrap_or(t);
    let t = t.strip_prefix('(').and_then(|s| s.strip_suffix(')')).unwrap_or(t);
    let hex: String = if t.len() == 36 {
        let groups: Vec<&str> = t.split('-').collect();
        if groups.len() != 5 || groups.iter().map(|g| g.len()).collect::<Vec<_>>() != [8, 4, 4, 4, 12] {
            return None;
        }
        groups.concat()
    } else if t.len() == 32 {
        t.to_string()
    } else {
        return None;
    };
    let mut v = [0u8; 16];
    for (i, item) in v.iter_mut().enumerate() {
        *item = u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some([v[3], v[2], v[1], v[0], v[5], v[4], v[7], v[6], v[8], v[9], v[10], v[11], v[12], v[13], v[14], v[15]])
}

/// A string as JSON text with the escaping of the default `JavaScriptEncoder` of `System.Text.Json`.
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for unit in s.encode_utf16() {
        match unit {
            0x22 => out.push_str("\\\""),
            0x5C => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x0C => out.push_str("\\f"),
            0x0A => out.push_str("\\n"),
            0x0D => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            0x20..=0x7E if !matches!(unit, 0x26 | 0x27 | 0x2B | 0x3C | 0x3E | 0x60) => {
                out.push(char::from(unit as u8));
            }
            _ => out.push_str(&format!("\\u{unit:04X}")),
        }
    }
    out.push('"');
    out
}

/// An optional string as JSON text (`null` when absent).
fn json_opt(s: &Option<String>) -> String {
    s.as_deref().map_or_else(|| "null".to_string(), json_string)
}

impl UserSettings {
    /// The JSON text of the settings, as `JsonSerializer.Serialize(this, jsonOptions)` writes it.
    pub fn to_json(&self) -> String {
        let nl = if cfg!(windows) { "\r\n" } else { "\n" };
        let fields = [
            ("UILanguage", json_opt(&self.ui_language)),
            ("ThemeMode", json_opt(&self.theme_mode)),
            ("LastLoadedFile", json_opt(&self.last_loaded_file)),
            ("MapIntensity", format_f32(self.map_intensity)),
            ("MapHighQuality", self.map_high_quality.to_string()),
            ("MapQualityLevel", json_opt(&self.map_quality_level)),
            ("ShowPopupInfo", self.show_popup_info.to_string()),
            ("ClientId", json_string(&guid_to_string(&self.client_id))),
            ("SendStatistics", self.send_statistics.to_string()),
            ("ViewAllControls", self.view_all_controls.to_string()),
            ("ShowPrintArea", self.show_print_area.to_string()),
            ("DefaultDescriptionLanguage", json_opt(&self.default_description_language)),
            ("NewEventMapStandard", json_opt(&self.new_event_map_standard)),
            ("NewEventDescriptionStandard", json_opt(&self.new_event_description_standard)),
            ("LiveloxSettings", json_opt(&self.livelox_settings)),
            ("LastUpdateCheck", self.last_update_check.to_string()),
        ];
        let body: Vec<String> = fields.iter().map(|(name, value)| format!("  \"{name}\": {value}")).collect();
        format!("{{{nl}{}{nl}}}", body.join(&format!(",{nl}")))
    }

    /// Reads settings from JSON text (`JsonSerializer.Deserialize<UserSettings>`); `None` when the text is not a
    /// JSON object or a field has the wrong type (the C# exception). A JSON `null` gives the default settings, as
    /// `?? new UserSettings()`.
    pub fn from_json(text: &str) -> Option<UserSettings> {
        let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        let object = match value {
            Value::Null => return Some(UserSettings::default()),
            Value::Object(object) => object,
            _ => return None,
        };
        let mut settings = UserSettings::default();
        for (name, v) in &object {
            let string = || -> Option<Option<String>> {
                match v {
                    Value::Null => Some(None),
                    Value::String(s) => Some(Some(s.clone())),
                    _ => None,
                }
            };
            let boolean = || v.as_bool();
            match name.as_str() {
                "UILanguage" => settings.ui_language = string()?,
                "ThemeMode" => settings.theme_mode = string()?,
                "LastLoadedFile" => settings.last_loaded_file = string()?,
                "MapIntensity" => settings.map_intensity = v.as_f64()? as f32,
                "MapHighQuality" => settings.map_high_quality = boolean()?,
                "MapQualityLevel" => settings.map_quality_level = string()?,
                "ShowPopupInfo" => settings.show_popup_info = boolean()?,
                "ClientId" => settings.client_id = parse_guid(v.as_str()?)?,
                "SendStatistics" => settings.send_statistics = boolean()?,
                "ViewAllControls" => settings.view_all_controls = boolean()?,
                "ShowPrintArea" => settings.show_print_area = boolean()?,
                "DefaultDescriptionLanguage" => settings.default_description_language = string()?,
                "NewEventMapStandard" => settings.new_event_map_standard = string()?,
                "NewEventDescriptionStandard" => settings.new_event_description_standard = string()?,
                "LiveloxSettings" => settings.livelox_settings = string()?,
                "LastUpdateCheck" => settings.last_update_check = v.as_i64()?,
                _ => {}
            }
        }
        Some(settings)
    }

    /// Initializes the settings of the process from a file (`Initialize`): the default settings if the file does
    /// not exist or cannot be read (a bad file is replaced the next time the settings are saved).
    pub fn initialize(path_name: &Path) {
        let settings =
            std::fs::read_to_string(path_name).ok().and_then(|text| UserSettings::from_json(&text)).unwrap_or_default();
        *CURRENT.lock().unwrap_or_else(PoisonError::into_inner) = Some((settings, Some(path_name.to_path_buf())));
    }

    /// The path given to [`UserSettings::initialize`] (`SettingsPath`).
    pub fn settings_path() -> Option<PathBuf> {
        CURRENT.lock().unwrap_or_else(PoisonError::into_inner).as_ref().and_then(|(_, p)| p.clone())
    }

    /// Runs a function on the settings of the process (`UserSettings.Current`); before `Initialize`, these are the
    /// default settings, which cannot be saved.
    pub fn with_current<R>(f: impl FnOnce(&mut UserSettings) -> R) -> R {
        let mut guard = CURRENT.lock().unwrap_or_else(PoisonError::into_inner);
        let (settings, _) = guard.get_or_insert_with(|| (UserSettings::default(), None));
        f(settings)
    }

    /// A copy of the settings of the process.
    pub fn current() -> UserSettings {
        UserSettings::with_current(|s| s.clone())
    }

    /// Saves the settings of the process to the path of `Initialize` (`UserSettings.Current.Save()`).
    pub fn save_current() -> std::io::Result<()> {
        let (settings, path) = {
            let mut guard = CURRENT.lock().unwrap_or_else(PoisonError::into_inner);
            let (settings, path) = guard.get_or_insert_with(|| (UserSettings::default(), None));
            (settings.clone(), path.clone())
        };
        let path = path.ok_or_else(|| std::io::Error::other("Initialize hasn't been called yet."))?;
        settings.save(&path)
    }

    /// Saves the settings to a file (`Save`): written to a temporary file that is then moved over the real one,
    /// so that a failure part way through never leaves a truncated file; up to 10 retries after a random pause of
    /// 30 to 300 ms when another program briefly holds the file.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = self.to_json();
        let mut temp_path = path.as_os_str().to_owned();
        temp_path.push(".tmp");
        let temp_path = PathBuf::from(temp_path);
        let mut retry_count = 0;
        loop {
            let result = std::fs::write(&temp_path, &json).and_then(|()| std::fs::rename(&temp_path, path));
            match result {
                Ok(()) => return Ok(()),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::PermissionDenied) || e.raw_os_error().is_some() => {
                    if retry_count == 10 {
                        return Err(e);
                    }
                    retry_count += 1;
                    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
                    std::thread::sleep(Duration::from_millis(30 + u64::from(nanos % 270)));
                }
                Err(e) => return Err(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The JSON text round-trips, with the .NET escaping and GUID format.
    #[test]
    fn json_round_trip() {
        let mut settings = UserSettings { last_loaded_file: Some("C:\\é<'+>.ppen".to_string()), ..Default::default() };
        settings.last_update_check = 1_765_000_000;
        settings.client_id = parse_guid("0f8fad5b-d9cb-469f-a165-70867728950e").unwrap();
        let json = settings.to_json();
        assert!(json.contains("\"LastLoadedFile\": \"C:\\\\\\u00E9\\u003C\\u0027\\u002B\\u003E.ppen\""));
        assert!(json.contains("\"ClientId\": \"0f8fad5b-d9cb-469f-a165-70867728950e\""));
        assert!(json.contains("\"MapIntensity\": 0.7,"));
        assert!(json.contains("\"LastUpdateCheck\": 1765000000"));
        assert_eq!(UserSettings::from_json(&json), Some(settings));
        assert!(UserSettings::from_json("{\"MapIntensity\": \"x\"}").is_none());
        assert_eq!(UserSettings::from_json("{\"Other\": 1}").map(|s| s.map_intensity), Some(0.7));
    }
}
