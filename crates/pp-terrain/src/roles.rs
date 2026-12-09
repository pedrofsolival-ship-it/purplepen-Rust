//! Roles of map symbols in the terrain model and the proposal of roles from symbol names.
//!
//! Port of `SymbolRole.cs`, `SymbolRoleDetector.cs` and `TerrainRoles` (in `TerrainModel.cs`).
//! Batch A (Haiku): `propose`, `format_roles`, `parse_roles`.

use std::collections::BTreeMap;

use serde::Deserialize;

/// The role of a map symbol in the terrain model (`SymbolRole`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
pub enum SymbolRole {
    /// The symbol is not used by the terrain model.
    None,
    /// Normal contour line (one contour interval).
    Contour,
    /// Index contour line (every n-th contour, drawn thicker).
    IndexContour,
    /// Form line (auxiliary contour at half the contour interval).
    FormLine,
    /// Slope tick: a short line on the lower side of a contour, pointing downhill.
    SlopeTick,
    /// A height value (contour value text or spot height) that can anchor absolute heights.
    Anchor,
    /// A relief feature that is listed but not modelled.
    InventoryOnly,
    /// A contour-like symbol excluded from the model.
    Excluded,
}

impl SymbolRole {
    /// Name of the role as written by the C# code (`Enum.ToString`).
    pub fn as_str(&self) -> &'static str {
        match self {
            SymbolRole::None => "None",
            SymbolRole::Contour => "Contour",
            SymbolRole::IndexContour => "IndexContour",
            SymbolRole::FormLine => "FormLine",
            SymbolRole::SlopeTick => "SlopeTick",
            SymbolRole::Anchor => "Anchor",
            SymbolRole::InventoryOnly => "InventoryOnly",
            SymbolRole::Excluded => "Excluded",
        }
    }

    /// Parses a role from its name; `None` (the Rust option) if the name is unknown.
    pub fn from_name(name: &str) -> Option<SymbolRole> {
        let role = match name {
            "None" => SymbolRole::None,
            "Contour" => SymbolRole::Contour,
            "IndexContour" => SymbolRole::IndexContour,
            "FormLine" => SymbolRole::FormLine,
            "SlopeTick" => SymbolRole::SlopeTick,
            "Anchor" => SymbolRole::Anchor,
            "InventoryOnly" => SymbolRole::InventoryOnly,
            "Excluded" => SymbolRole::Excluded,
            _ => return None,
        };
        Some(role)
    }
}

/// The geometric kind of a symbol definition (`SymbolGeometry`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum SymbolGeometry {
    /// Point symbol.
    Point,
    /// Line symbol.
    Line,
    /// Area symbol.
    Area,
    /// Text symbol.
    Text,
    /// Any other kind (rectangle, image, graphics...).
    Other,
}

/// A proposed role for a symbol, with the reason (`RoleProposal`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleProposal {
    /// The proposed role.
    pub role: SymbolRole,
    /// What the proposal is based on: "name", "hidden" or "" when there is no proposal.
    pub basis: String,
    /// True if the user should check the proposal.
    pub uncertain: bool,
}

/// Words that identify an index contour by name, in the languages most often found in OCAD symbol sets.
const INDEX_CONTOUR_WORDS: &[&str] = &[
    "index contour",
    "curva mestra",
    "courbe maîtresse",
    "courbe maitresse",
    "zählkurve",
    "curva maestra",
    "curva directora",
];

/// Words that identify a form line by name.
const FORM_LINE_WORDS: &[&str] = &[
    "form line",
    "formline",
    "auxiliary contour",
    "curva auxiliar",
    "courbe intermédiaire",
    "courbe intermediaire",
    "formlinie",
    "hilfskurve",
];

/// Words that identify a slope tick by name.
const SLOPE_TICK_WORDS: &[&str] = &[
    "slope line",
    "slope tick",
    "traço de inclinação",
    "traço de pendente",
    "tiret de pente",
    "fallstrich",
    "línea de pendiente",
];

/// Words that identify a height value (anchor) by name.
const HEIGHT_VALUE_WORDS: &[&str] =
    &["contour value", "spot height", "height value", "cota", "point coté", "höhenzahl", "höhenkote"];

/// Words that identify a contour line by name.
const CONTOUR_WORDS: &[&str] =
    &["contour", "curva de nível", "curva de nivel", "courbe de niveau", "höhenkurve", "höhenlinie"];

/// Words that identify a reference layer (lidar, base map, template, draft) by name.
const REFERENCE_LAYER_WORDS: &[&str] = &["lidar", "base map", "basemap", "template", "draft"];

/// Words that identify a relief feature that is listed but not modelled.
const INVENTORY_WORDS: &[&str] = &[
    "cliff",
    "rock face",
    "knoll",
    "depression",
    "earth bank",
    "earth wall",
    "erosion gully",
    "pit",
    "falésia",
    "penhasco",
    "cômoro",
    "depressão",
    "talude",
];

/// Proposes the role of one symbol from its name, geometry and visibility (`SymbolRoleDetector.Propose`).
pub fn propose(symbol_id: &str, name: &str, geometry: SymbolGeometry, hidden: bool) -> RoleProposal {
    // The C# code receives the id but does not use it in the decision.
    let _ = symbol_id;
    let lower_name = name.to_lowercase();
    let role = role_from_name(&lower_name, geometry);

    if role == SymbolRole::None {
        return RoleProposal { role: SymbolRole::None, basis: String::new(), uncertain: false };
    }

    let is_contour_like = matches!(role, SymbolRole::Contour | SymbolRole::IndexContour | SymbolRole::FormLine);
    if is_contour_like && (hidden || contains_any(&lower_name, REFERENCE_LAYER_WORDS)) {
        // A hidden contour layer, or one named as a reference layer, would duplicate or contradict the
        // drawn contours: propose to list it but keep it out of the model.
        let basis = if hidden { "hidden" } else { "name" };
        return RoleProposal { role: SymbolRole::Excluded, basis: basis.to_string(), uncertain: true };
    }

    RoleProposal { role, basis: "name".to_string(), uncertain: false }
}

/// Decides the role from the lower-case name and the geometric kind. Returns `None` if the name says nothing.
fn role_from_name(lower_name: &str, geometry: SymbolGeometry) -> SymbolRole {
    if contains_any(lower_name, SLOPE_TICK_WORDS) && matches!(geometry, SymbolGeometry::Point | SymbolGeometry::Line) {
        return SymbolRole::SlopeTick;
    }
    if contains_any(lower_name, HEIGHT_VALUE_WORDS) && matches!(geometry, SymbolGeometry::Text | SymbolGeometry::Point)
    {
        return SymbolRole::Anchor;
    }

    if geometry == SymbolGeometry::Line {
        if contains_any(lower_name, INDEX_CONTOUR_WORDS) {
            return SymbolRole::IndexContour;
        }
        if contains_any(lower_name, FORM_LINE_WORDS) {
            return SymbolRole::FormLine;
        }
        if contains_any(lower_name, CONTOUR_WORDS) {
            return SymbolRole::Contour;
        }
    }

    if contains_any(lower_name, INVENTORY_WORDS) {
        return SymbolRole::InventoryOnly;
    }

    SymbolRole::None
}

/// Returns true if the text contains any of the words (ordinal, case-sensitive substring test).
fn contains_any(text: &str, words: &[&str]) -> bool {
    words.iter().any(|word| text.contains(word))
}

/// Formats roles as text, ordered by symbol id, leaving out `None` (`TerrainRoles.Format`).
///
/// Entries have the form `id=Role` and are separated by `;`. The map keeps the ids in byte order, which
/// is the ordinal order of the C# code for the ASCII ids of the symbol sets.
pub fn format_roles(roles: &BTreeMap<String, SymbolRole>) -> String {
    let mut text = String::new();
    for (id, role) in roles {
        if *role == SymbolRole::None {
            continue;
        }
        if !text.is_empty() {
            text.push(';');
        }
        text.push_str(id);
        text.push('=');
        text.push_str(role.as_str());
    }
    text
}

/// Parses roles from text, ignoring entries that cannot be understood (`TerrainRoles.Parse`).
///
/// Each entry has the form `id=Role`: the id is the text before the first `=` (trimmed), and an entry is
/// ignored if the `=` is missing or first, if the role name is unknown or if the role is `None`. A later
/// entry for the same id overwrites an earlier one. Surrounding whitespace of the role name is ignored,
/// as `Enum.TryParse` ignores it in the C# code.
pub fn parse_roles(text: &str) -> BTreeMap<String, SymbolRole> {
    let mut roles = BTreeMap::new();
    for entry in text.split(';') {
        let Some(equals) = entry.find('=') else {
            continue;
        };
        if equals == 0 {
            continue;
        }
        let Some(role) = SymbolRole::from_name(entry[equals + 1..].trim()) else {
            continue;
        };
        if role == SymbolRole::None {
            continue;
        }
        roles.insert(entry[..equals].trim().to_string(), role);
    }
    roles
}
