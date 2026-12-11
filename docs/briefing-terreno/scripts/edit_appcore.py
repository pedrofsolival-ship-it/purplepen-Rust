import sys
def sub(path, old, new, count=1):
    s=open(path).read(); n=s.count(old)
    if n!=count: sys.exit(f"{path}: expected {count} got {n} for {old[:80]!r}")
    open(path,'w').write(s.replace(old,new))
def cut(path, start, end_incl):
    s=open(path).read(); i=s.index(start); j=s.index(end_incl,i)+len(end_incl)
    open(path,'w').write(s[:i]+s[j:])

p='crates/pp-app-core/src/dialogs.rs'
sub(p,'mod terrain_settings;\nmod terrain_view;\n','')
sub(p,'pub use terrain_settings::{TerrainSettingsDialogViewModel, TerrainSymbolRow};\npub use terrain_view::{TerrainViewDialogViewModel, TerrainViewTab};\n','')
p='crates/pp-app-core/src/lib.rs'
sub(p,'    check::<dialogs::TerrainSettingsDialogViewModel>();\n    check::<dialogs::TerrainViewDialogViewModel>();\n','')
p='crates/pp-app-core/src/ui_text.rs'
cut(p,'/// `MiscText.TerrainDemFilter`.\n','}\n')
cut(p,'/// `MiscText.TerrainNeedsOcadMap`.\n','"Terrain model files created:\\n{0}")\n}\n')
p='crates/pp-app-core/src/main_window_commands.rs'
sub(p,'    cmd!("ExportTerrainModelCommand", "export_terrain_model"),\n','')
sub(p,'    cmd!("TerrainSettingsCommand", "terrain_settings"),\n','')
sub(p,'            "export_terrain_model" => self.export_terrain_model(),\n','')
sub(p,'            "terrain_settings" => self.terrain_settings()?,\n','')
cut(p,'    /// `TerrainSettings`.\n','''            Err(e) => error_message(dialogs.as_ref(), &e.to_string()),
        }
    }

''')
sub(p,'TeamVariationsDialogViewModel, TerrainSettingsDialogViewModel, TextPropertiesDialogViewModel,','TeamVariationsDialogViewModel, TextPropertiesDialogViewModel,')

p='crates/pp-app-core/src/distance_climb.rs'
sub(p,'use pp_core::climb_source::TerrainModelState;\n','')
sub(p,'''    /// The state of the terrain model (`TerrainState`).
    pub terrain_state: TerrainModelState,
    /// Contours whose level is ambiguous or unknown (`UncertainContours`).
    pub uncertain_contours: usize,
''','')
sub(p,'            terrain_state: TerrainModelState::NoOcadMap,\n            uncertain_contours: 0,\n','')
cut(p,'    /// `IsTerrainNotConfigured`.\n','''    /// `HasUncertainContours`.
    pub fn has_uncertain_contours(&self) -> bool {
        self.uncertain_contours > 0
    }

''')
sub(p,'''        self.terrain_state = controller.terrain_model_state();
        self.uncertain_contours = controller
            .terrain_model()
            .map_or(0, |terrain| terrain.model.ambiguous_contours() + terrain.model.unlevelled_contours());
''','')

p='crates/pp-app-core/tests/dialogs_print_export_text_tests.rs'
sub(p,'    TerrainSettingsDialogViewModel, TerrainSymbolRow, TextPropertiesDialogViewModel,','    TextPropertiesDialogViewModel,')
sub(p,'use pp_terrain::inventory::SymbolInventoryRow;\nuse pp_terrain::roles::{SymbolGeometry, SymbolRole};\n','')
cut(p,'// ----- Terrain settings -----\n','    assert!(!vm.is_analyzing && vm.analysis_failed && !vm.has_analysis);\n}\n\n')
p='crates/pp-app-core/Cargo.toml'
sub(p,'''# The ported C# tests: the Skia map services that read the sample map
# (TerrainModelTests); no cycle, pp-skia does not depend on pp-app-core.''','''# The ported C# tests: the Skia map services that read the sample map;
# no cycle, pp-skia does not depend on pp-app-core.''')
