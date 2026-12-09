//! The symbol table of a map with the proposed role of each symbol (`MapInventory.cs` and
//! `TerrainRoles.Proposed`).
//!
//! In the pilot the rows come from `inventory.json`; reading them from a map file belongs to phase 3.
//! Batch A (Haiku).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::roles::{RoleProposal, SymbolGeometry, SymbolRole, propose};

/// One row of the symbol table (`SymbolInventoryRow`).
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolInventoryRow {
    /// Id of the symbol, such as "101.0".
    pub symbol_id: String,
    /// Name of the symbol in the map file.
    pub name: String,
    /// Geometric kind of the symbol.
    pub geometry: SymbolGeometry,
    /// True if the symbol is hidden in the map file.
    pub hidden: bool,
    /// Number of objects with the symbol.
    pub object_count: i32,
    /// Number of those objects that are closed paths.
    pub closed_count: i32,
    /// Proposed role of the symbol.
    pub proposal: RoleProposal,
}

impl SymbolInventoryRow {
    /// Creates a row with no objects and computes its proposed role.
    pub fn new(symbol_id: &str, name: &str, geometry: SymbolGeometry, hidden: bool) -> SymbolInventoryRow {
        SymbolInventoryRow {
            symbol_id: symbol_id.to_string(),
            name: name.to_string(),
            geometry,
            hidden,
            object_count: 0,
            closed_count: 0,
            proposal: propose(symbol_id, name, geometry, hidden),
        }
    }

    /// Orders rows by symbol number (integer part, then fraction), then by id (`SymbolInventoryRow.CompareTo`).
    pub fn compare(&self, other: &SymbolInventoryRow) -> Ordering {
        sort_key(&self.symbol_id).cmp(&sort_key(&other.symbol_id)).then_with(|| self.symbol_id.cmp(&other.symbol_id))
    }
}

/// Converts an id such as "101.12" to a number that sorts by integer part, then by fraction.
///
/// The integer part is parsed as `i64` (surrounding white space is ignored, as in `long.TryParse`); if it
/// fails the key is `i64::MAX`. The fraction after the first `.` is parsed the same way and is 0 if it
/// fails. Arithmetic wraps, as the unchecked C# arithmetic does.
fn sort_key(symbol_id: &str) -> i64 {
    let mut parts = symbol_id.split('.');
    let whole_text = parts.next().unwrap_or("");
    let Ok(whole) = whole_text.trim().parse::<i64>() else {
        return i64::MAX;
    };
    let fraction = parts.next().and_then(|text| text.trim().parse::<i64>().ok()).unwrap_or(0);
    whole.wrapping_mul(100_000).wrapping_add(fraction)
}

/// Sorts rows in the order of the C# inventory.
pub fn sort_rows(rows: &mut [SymbolInventoryRow]) {
    rows.sort_by(SymbolInventoryRow::compare);
}

/// The roles proposed from the symbol table, leaving out symbols without a role (`TerrainRoles.Proposed`).
pub fn proposed_roles(rows: &[SymbolInventoryRow]) -> BTreeMap<String, SymbolRole> {
    let mut roles = BTreeMap::new();
    for row in rows {
        if row.proposal.role != SymbolRole::None {
            roles.insert(row.symbol_id.clone(), row.proposal.role);
        }
    }
    roles
}
