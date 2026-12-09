//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/DistanceClimbPanel.axaml
//! ViewModel Rust: DistanceClimbViewModel
//! Ligacoes sem correspondencia (3):
//!   - L95 Button Command=TerrainSettingsCommand -> terrain_settings (nao encontrado)
//!   - L145 Button Command=$parent[ItemsControl].((vm:DistanceClimbViewModel)DataContext).DeleteRouteCommand -> $parent[items_control].((vm:distance_climb_view_model)data_context).delete_route (nao encontrado)
//!   - L160 Button Command=ResetClimbCommand -> reset_climb (nao encontrado)
//! Handlers de code-behind (0):

use pp_app_core::distance_climb::DistanceClimbViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut DistanceClimbViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    if vm.has_legs {
        // Grid colunas=[*,Auto,Auto] linhas=[]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            ui.label("Leg" /* DistanceClimb_LegHeader */);
            ui.label("Distance" /* DistanceClimb_DistanceHeader */);
            ui.label("Climb" /* DistanceClimb_ClimbHeader */);
            ui.end_row();
        });
    }
    // Dock=Top
    if !vm.has_legs {
        ui.label("This course has no legs to measure." /* DistanceClimb_NoLegs */);
    }
    if vm.has_legs {
        for (k, fila) in vm.legs.iter().enumerate() {
            if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &(fila.label).to_string(), 0.0).clicked() { /* TODO SelectedIndex */ }
        }
    }
    // Dock=Bottom
    if vm.has_legs {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            // StackPanel: espacamento 3
            ui.vertical(|ui| {
                // Grid colunas=[*,Auto,Auto] linhas=[]
                egui::Grid::new("grelha_2").show(ui, |ui| {
                    ui.label("Total along the best routes" /* DistanceClimb_TotalLabel */);
                    ui.label((vm.total_distance_text).to_string());
                    ui.label((vm.total_climb_text).to_string());
                    ui.end_row();
                });
                if vm.has_map_issue_leg {
                    // Grid colunas=[*,Auto] linhas=[]
                    egui::Grid::new("grelha_3").show(ui, |ui| {
                        ui.label("Map issue to start, along the marked route (not in the total)" /* DistanceClimb_MapIssueLabel */);
                        ui.label((vm.map_issue_distance_text).to_string());
                        ui.end_row();
                    });
                }
                if vm.has_legs_without_routes() {
                    // StackPanel: espacamento 4
                    ui.horizontal(|ui| {
                        ui.label("Legs without route options (measured in a straight line):" /* DistanceClimb_LegsWithoutRoutesLabel */);
                        ui.label((vm.legs_without_routes).to_string());
                    });
                }
                // Grid colunas=[*,Auto] linhas=[]
                egui::Grid::new("grelha_4").show(ui, |ui| {
                    if vm.total_climb_uncertainty_text {
                        // StackPanel: espacamento 4
                        ui.horizontal(|ui| {
                            ui.label("Computed climb, uncertainty" /* DistanceClimb_ComputedClimbLabel */);
                            ui.label((vm.total_climb_uncertainty_text).to_string());
                        });
                    }
                    if crate::controlos::botao(ui, "Apply to course" /* DistanceClimb_ApplyToCourseButton */, crate::controlos::EstiloBotao::Normal).clicked() { vm.apply_climb_to_course(/* TODO args */); }
                    ui.end_row();
                });
                if vm.can_configure_terrain() {
                    // Grid colunas=[*,Auto] linhas=[]
                    egui::Grid::new("grelha_5").show(ui, |ui| {
                        ui.vertical(|ui| {
                            if vm.is_terrain_not_configured() {
                                ui.label("Set the contour interval to have the climb computed from the map." /* DistanceClimb_TerrainNotConfigured */);
                            }
                            if vm.is_terrain_building() {
                                ui.label("Computing the terrain model of the map..." /* DistanceClimb_TerrainBuilding */);
                            }
                            if vm.is_terrain_unavailable() {
                                ui.label("The map has no contour lines that could be used." /* DistanceClimb_TerrainUnavailable */);
                            }
                            if vm.has_uncertain_contours() {
                                // StackPanel: espacamento 4
                                ui.horizontal(|ui| {
                                    ui.label("Contours with a guessed level or none:" /* DistanceClimb_UncertainContoursLabel */);
                                    ui.label((vm.uncertain_contours).to_string());
                                });
                            }
                        });
                        if crate::controlos::botao(ui, "Terrain model..." /* DistanceClimb_TerrainSettingsButton */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO C#: Command=TerrainSettingsCommand (sem metodo terrain_settings no ViewModel Rust) */ }
                        ui.end_row();
                    });
                }
            });
        });
    }
    // Dock=Bottom
    if vm.has_legs {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            // StackPanel: espacamento 4
            ui.vertical(|ui| {
                // Grid colunas=[*,Auto] linhas=[]
                egui::Grid::new("grelha_6").show(ui, |ui| {
                    ui.label("Route options of the selected leg" /* DistanceClimb_RoutesHeader */);
                    if !vm.is_drawing_route {
                        if crate::controlos::botao(ui, "Draw route" /* DistanceClimb_DrawRouteButton */, crate::controlos::EstiloBotao::Normal).clicked() { vm.draw_route(/* TODO args */); }
                    }
                    if vm.is_drawing_route {
                        if crate::controlos::botao(ui, "Save route" /* DistanceClimb_SaveRouteButton */, crate::controlos::EstiloBotao::Normal).clicked() { vm.save_route(/* TODO args */); }
                    }
                    ui.end_row();
                });
                if !vm.has_selected_leg() {
                    ui.label("Select a leg to see and draw its route options." /* DistanceClimb_SelectLegHint */);
                }
                if vm.has_selected_leg() {
                    for (k, fila) in vm.routes.iter().enumerate() {
                        if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &(fila.number()).to_string(), 0.0).clicked() { /* TODO SelectedIndex */ }
                    }
                }
                if vm.selected_leg {
                    ui.label("No route options yet. Use Draw route." /* DistanceClimb_NoRoutesHint */);
                }
            });
        });
    }
    resultado
}
