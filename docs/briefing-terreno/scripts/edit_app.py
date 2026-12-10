import sys
def sub(path, old, new, count=1):
    s=open(path).read(); n=s.count(old)
    if n!=count: sys.exit(f"{path}: expected {count} got {n} for {old[:80]!r}")
    open(path,'w').write(s.replace(old,new))
def cut(path, start, end_incl):
    s=open(path).read(); i=s.index(start); j=s.index(end_incl,i)+len(end_incl)
    open(path,'w').write(s[:i]+s[j:])
item_tail='''        parametro: None,
        atalho: None,
        icone: None,
        marcada: None,
        alternancia: None,
        visivel: None,
        ativa: None,
    }),
'''
p='crates/pp-app/src/menus_gerados.rs'
for title,cmd in [('"Create _Terrain Model Files...", "MainFrame_exportTerrainModelMenu_Text"','ExportTerrainModelCommand'),('"_Terrain Model...", "MainFrame_terrainSettingsMenu_Text"','TerrainSettingsCommand')]:
    sub(p,f'''    Entrada::Item(Item {{
        titulo: Titulo::Texto({title}),
        comando: "{cmd}",
'''+item_tail,'')
sub(p,'''//! item "Check for _Updates..." of the Help menu (`CheckForUpdatesCommand`, new in Rust) was added by hand.''','''//! item "Check for _Updates..." of the Help menu (`CheckForUpdatesCommand`, new in Rust) was added by hand, and the
//! two items of the terrain model ("Create _Terrain Model Files..." and "_Terrain Model...") were removed by hand: the
//! terrain model is no longer part of this program.''')

p='crates/pp-app/src/janelas/mod.rs'
sub(p,'pub mod terrain_settings;\npub mod terrain_view;\npub mod terrain_view_2d;\npub mod terrain_view_3d;\n','')
sub(p,'        TerrainSettingsDialogViewModel => terrain_settings::desenhar,\n        TerrainViewDialogViewModel => terrain_view::desenhar,\n','')
p='crates/pp-app/src/dialogos.rs'
sub(p,'    TerrainSettingsDialogViewModel,\n    TerrainViewDialogViewModel,\n','')
p='crates/pp-app/src/janela_principal.rs'
sub(p,'        AcaoPainel::Terreno => vm.execute_command("TerrainSettingsCommand", None).map(|_| ()),\n','')
p='crates/pp-app/src/galeria.rs'
sub(p,'            | "ErrorDetails"\n            | "TerrainView"\n            | "TerrainView3D"\n','            | "ErrorDetails"\n')
cut(p,'        "TerrainView" | "TerrainView3D" => {\n','            servico.show_dialog(&mut vm);\n        }\n')
p='crates/pp-app/src/paineis.rs'
sub(p,'    /// "Terrain model..." (`TerrainSettingsCommand`).\n    Terreno,\n','')
sub(p,'the legs, the totals and terrain state, the route options of\n/// the selected leg.','the legs, the totals, the route options of the selected leg.')
cut(p,'                if d.can_configure_terrain() {\n','''                        acao = Some(AcaoPainel::Terreno);
                    }
                }
''')
sub(p,'    use pp_core::climb_source::TerrainModelState;\n','')
sub(p,'            terrain_state: TerrainModelState::NotConfigured,\n            uncertain_contours: 9,\n','')
