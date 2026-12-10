//! `TerrainSettingsDialogViewModel`: the contour interval, the index contours and the role of each symbol of the
//! map in the terrain model, with the analysis of the model.

use crate::SharedController;
use pp_terrain::inventory::SymbolInventoryRow;
use pp_terrain::map_source::MapInventory;
use pp_terrain::model::TerrainModel;
use pp_terrain::roles::{SymbolGeometry, SymbolRole, format_roles, parse_roles};
use std::collections::BTreeMap;

/// `TerrainSymbolRow.RoleOrder`: the roles in the order of the list of choices.
pub const ROLE_ORDER: [SymbolRole; 8] = [
    SymbolRole::None,
    SymbolRole::Contour,
    SymbolRole::IndexContour,
    SymbolRole::FormLine,
    SymbolRole::SlopeTick,
    SymbolRole::Anchor,
    SymbolRole::InventoryOnly,
    SymbolRole::Excluded,
];

/// `TerrainSymbolRow`: a symbol of the map and the role chosen for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainSymbolRow {
    /// `SymbolId`.
    pub symbol_id: String,
    /// `Name`.
    pub name: String,
    /// `GeometryIndex`: the number of `SymbolGeometry` (point 0, line 1, area 2, text 3, other 4).
    pub geometry_index: i32,
    /// `ObjectCount`.
    pub object_count: i32,
    /// `Hidden`.
    pub hidden: bool,
    /// `RoleIndex`: the position of the role in [`ROLE_ORDER`].
    pub role_index: i32,
}

impl TerrainSymbolRow {
    /// `new TerrainSymbolRow(row, role)`.
    pub fn new(row: &SymbolInventoryRow, role: SymbolRole) -> TerrainSymbolRow {
        let geometry_index = match row.geometry {
            SymbolGeometry::Point => 0,
            SymbolGeometry::Line => 1,
            SymbolGeometry::Area => 2,
            SymbolGeometry::Text => 3,
            SymbolGeometry::Other => 4,
        };
        TerrainSymbolRow {
            symbol_id: row.symbol_id.clone(),
            name: row.name.clone(),
            geometry_index,
            object_count: row.object_count,
            hidden: row.hidden,
            role_index: ROLE_ORDER.iter().position(|r| *r == role).unwrap_or(0) as i32,
        }
    }

    /// `GeometryGlyph`.
    pub fn geometry_glyph(&self) -> &'static str {
        match self.geometry_index {
            0 => "●",
            1 => "─",
            2 => "▧",
            3 => "T",
            _ => "",
        }
    }

    /// `Role`: the role of the index, which is limited to the list.
    pub fn role(&self) -> SymbolRole {
        ROLE_ORDER[self.role_index.clamp(0, ROLE_ORDER.len() as i32 - 1) as usize]
    }
}

/// `TerrainSettingsDialogViewModel`. The `decimal?` properties are `Option<f64>`. The `Analyze` function of C#
/// is replaced by the two halves of `RunAnalysis` (see [`TerrainSettingsDialogViewModel::begin_run_analysis`]);
/// [`TerrainSettingsDialogViewModel::analysis_available`] says whether `Analyze` was set.
#[derive(Clone)]
pub struct TerrainSettingsDialogViewModel {
    /// The controller whose model the interface analyses (the closure `Analyze` of the main window).
    pub controller: Option<SharedController>,
    /// Is there an analysis to run (`Analyze != null`)?
    pub analysis_available: bool,
    /// `Symbols`.
    pub symbols: Vec<TerrainSymbolRow>,
    /// `ContourInterval`.
    pub contour_interval: Option<f64>,
    /// `IndexEvery`.
    pub index_every: Option<f64>,
    /// `MapScaleText`.
    pub map_scale_text: String,
    /// `IsAnalyzing`.
    pub is_analyzing: bool,
    /// `HasAnalysis`.
    pub has_analysis: bool,
    /// `AnalysisFailed`.
    pub analysis_failed: bool,
    /// `LevelledContours`.
    pub levelled_contours: i32,
    /// `AmbiguousContours`.
    pub ambiguous_contours: i32,
    /// `UnlevelledContours`.
    pub unlevelled_contours: i32,
    /// `TicksText`.
    pub ticks_text: String,
    /// `IndexText`.
    pub index_text: String,
    /// `LevelRangeText`.
    pub level_range_text: String,
    /// The model built by the last analysis, for the terrain viewer.
    pub analysis_model: Option<std::sync::Arc<pp_terrain::map_source::MapTerrainModel>>,
}

impl Default for TerrainSettingsDialogViewModel {
    fn default() -> Self {
        TerrainSettingsDialogViewModel {
            controller: None,
            analysis_available: false,
            symbols: Vec::new(),
            contour_interval: Some(0.0),
            index_every: Some(5.0),
            map_scale_text: String::new(),
            is_analyzing: false,
            has_analysis: false,
            analysis_failed: false,
            levelled_contours: 0,
            ambiguous_contours: 0,
            unlevelled_contours: 0,
            ticks_text: String::new(),
            index_text: String::new(),
            level_range_text: String::new(),
            analysis_model: None,
        }
    }
}

impl TerrainSettingsDialogViewModel {
    /// `LoadSymbols`: the symbols of the map with the roles of the text (or the proposed roles when it is empty).
    pub fn load_symbols(&mut self, inventory: &MapInventory, terrain_roles: Option<&str>) {
        let roles: BTreeMap<String, SymbolRole> = match terrain_roles {
            Some(text) if !text.is_empty() => parse_roles(text),
            _ => inventory.proposed_roles(),
        };
        self.map_scale_text =
            format!("1:{}", pp_dotnet::custom_format::format_f64(f64::from(inventory.map_scale), 0, 0));
        self.symbols.clear();
        for row in &inventory.rows {
            let role = roles.get(&row.symbol_id).copied().unwrap_or(SymbolRole::None);
            let relevant_kind =
                matches!(row.geometry, SymbolGeometry::Line | SymbolGeometry::Point | SymbolGeometry::Text);
            if role == SymbolRole::None
                && row.proposal.role == SymbolRole::None
                && !(relevant_kind && row.object_count > 0)
            {
                continue;
            }
            self.symbols.push(TerrainSymbolRow::new(row, role));
        }
    }

    /// `RolesText`: the roles of the symbols (the ones with a role) as text.
    pub fn roles_text(&self) -> String {
        let mut roles = BTreeMap::new();
        for row in &self.symbols {
            if row.role() != SymbolRole::None {
                roles.insert(row.symbol_id.clone(), row.role());
            }
        }
        format_roles(&roles)
    }

    /// `ContourIntervalMeters`.
    pub fn contour_interval_meters(&self) -> f32 {
        self.contour_interval.unwrap_or(0.0).max(0.0) as f32
    }

    /// `IndexEveryValue`.
    pub fn index_every_value(&self) -> i32 {
        self.index_every.unwrap_or(5.0).max(1.0) as i32
    }

    /// `CanRunAnalysis`.
    pub fn can_run_analysis(&self) -> bool {
        self.analysis_available && !self.is_analyzing
    }

    /// `RunAnalysisCommand`, first half: when the analysis can run, marks it as running and returns the roles
    /// and the interval of index contours that the interface gives to the analysis (`Analyze(RolesText,
    /// IndexEveryValue)`); `None` when it cannot run.
    pub fn begin_run_analysis(&mut self) -> Option<(String, i32)> {
        if !self.can_run_analysis() {
            return None;
        }
        self.is_analyzing = true;
        self.has_analysis = false;
        self.analysis_failed = false;
        self.analysis_model = None;
        Some((self.roles_text(), self.index_every_value()))
    }

    /// `RunAnalysisCommand`, second half: takes the model that the analysis built (`None` when it failed).
    pub fn end_run_analysis(&mut self, model: Option<&TerrainModel>) {
        self.is_analyzing = false;
        let Some(model) = model.filter(|m| m.is_usable()) else {
            self.analysis_failed = true;
            return;
        };
        self.levelled_contours = model.levelled_contours() as i32;
        self.ambiguous_contours = model.ambiguous_contours() as i32;
        self.unlevelled_contours = model.unlevelled_contours() as i32;
        let solution = model.solution();
        let (mut ticks_on_contours, mut ticks_agreeing) = (0, 0);
        for tick in &solution.ticks {
            if tick.chain_index >= 0 && solution.chains.get(tick.chain_index as usize).is_some_and(|c| c.has_level) {
                ticks_on_contours += 1;
                if tick.agrees {
                    ticks_agreeing += 1;
                }
            }
        }
        self.ticks_text = format!("{ticks_agreeing} / {ticks_on_contours}");
        self.index_text = format!("{} / {}", solution.index_chains - solution.index_violations, solution.index_chains);
        let levels: Vec<i32> = solution.chains.iter().filter(|c| c.has_level).map(|c| c.level).collect();
        self.level_range_text = match (levels.iter().min(), levels.iter().max()) {
            (Some(low), Some(high)) if high >= low => (high - low).to_string(),
            _ => String::new(),
        };
        self.has_analysis = true;
    }
}
