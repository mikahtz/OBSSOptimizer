use crate::models::*;
use crate::optimizer;
use crate::scanner::run_full_scan;
use crate::ICON_PNG;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use std::path::PathBuf;

// SSuite Crimson Dark palette (matches Spire / SZG / SMix / SDeck)
const BG_APP: Color32 = Color32::from_rgb(0x11, 0x11, 0x16);
const BG_SIDEBAR: Color32 = Color32::from_rgb(0x0D, 0x0D, 0x12);
const BG_CARD: Color32 = Color32::from_rgb(0x18, 0x18, 0x20);
const BG_CARD_ALT: Color32 = Color32::from_rgb(0x1D, 0x1D, 0x27);
const BORDER: Color32 = Color32::from_rgb(0x28, 0x28, 0x35);
const ACCENT: Color32 = Color32::from_rgb(0xFF, 0x54, 0x68);
const ACCENT_DARK: Color32 = Color32::from_rgb(0xD6, 0x24, 0x44);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF3, 0xF4, 0xF8);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x96, 0x99, 0xAA);
const GREEN: Color32 = Color32::from_rgb(0x34, 0xD3, 0x99);
const AMBER: Color32 = Color32::from_rgb(0xFB, 0xBF, 0x24);
const BLUE: Color32 = Color32::from_rgb(0x60, 0xA5, 0xFA);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Summary,
    Recommendations,
    SceneOptimizer,
    ObsSettings,
    WindowsSettings,
    MediaBackups,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecFilter {
    All,
    PendingOnly,
    ObsGlobal,
    Escenas,
    Plugins,
    Multimedia,
    Windows,
}

pub struct ObssOptimizerApp {
    tab: Tab,
    rec_filter: RecFilter,
    report: ScanReport,
    tuning: TuningSettings,
    scene_opt: SceneOptOptions,
    backups: Vec<BackupEntry>,
    activity_log: Vec<String>,
    last_admin_script: Option<PathBuf>,
    logo_texture: Option<egui::TextureHandle>,
    status_toast: Option<(String, bool)>,
    media_target_fps: u32,
}

impl ObssOptimizerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_ssuite_theme(&cc.egui_ctx);
        let logo_texture = load_logo_texture(&cc.egui_ctx);
        let report = run_full_scan();
        let tuning = sync_tuning_from_report(&report);
        let mut scene_opt = SceneOptOptions::default();
        if let Some(pos) = report
            .scenes
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(&report.obs.active_scene_collection))
        {
            scene_opt.selected_collection_idx = pos;
        }
        let backups = optimizer::list_backups();
        let activity_log = vec![format!(
            "Escaneo inicial completado ({}) — Puntuación actual: {}/100.",
            report.timestamp, report.score
        )];

        Self {
            tab: Tab::Summary,
            rec_filter: RecFilter::All,
            report,
            tuning,
            scene_opt,
            backups,
            activity_log,
            last_admin_script: None,
            logo_texture,
            status_toast: None,
            media_target_fps: 30,
        }
    }

    fn rescan(&mut self) {
        self.report = run_full_scan();
        self.tuning = sync_tuning_from_report(&self.report);
        self.backups = optimizer::list_backups();
        self.push_log(format!(
            "Re-escaneo completado ({}) — Puntuación: {}/100.",
            self.report.timestamp, self.report.score
        ));
    }

    fn push_log(&mut self, msg: String) {
        self.activity_log.insert(0, msg);
        if self.activity_log.len() > 80 {
            self.activity_log.truncate(80);
        }
    }

    fn apply_actions(&mut self, actions: Vec<RecAction>) {
        if actions.is_empty() {
            self.status_toast = Some(("No hay ajustes seleccionados para aplicar.".into(), false));
            return;
        }
        let (logs, pending_admin) = optimizer::apply_selected_recommendations(&self.report, &actions);
        for l in logs.into_iter().rev() {
            self.push_log(l);
        }
        if !pending_admin.is_empty() {
            match optimizer::export_admin_script(&self.report, &pending_admin) {
                Ok(p) => {
                    self.push_log(format!("Script Admin exportado: {}", p.display()));
                    self.last_admin_script = Some(p.clone());
                    if let Err(e) = optimizer::run_script_elevated(&p) {
                        self.push_log(format!("✗ UAC cancelado o falló: {}", e));
                    } else {
                        self.push_log("✓ Script Admin ejecutado con elevación UAC.".into());
                    }
                }
                Err(e) => self.push_log(format!("Error exportando script Admin: {}", e)),
            }
        }
        self.rescan();
        self.status_toast = Some((
            format!("Optimización aplicada — Puntuación: {}/100", self.report.score),
            true,
        ));
    }

    fn apply_all_pending_recommended(&mut self) {
        let actions: Vec<RecAction> = self
            .report
            .recommendations
            .iter()
            .filter(|r| !r.already_applied && r.action != RecAction::ManualHint)
            .map(|r| r.action.clone())
            .collect();
        self.apply_actions(actions);
    }

    fn export_and_optionally_run_admin(&mut self, run_now: bool) {
        let actions: Vec<RecAction> = self
            .report
            .recommendations
            .iter()
            .filter(|r| r.requires_admin && !r.already_applied)
            .map(|r| r.action.clone())
            .collect();
        let actions = if actions.is_empty() {
            vec![
                RecAction::OptimizeMmcssNetwork,
                RecAction::DisableUsbSelectiveSuspend,
                RecAction::AddDefenderExclusions,
            ]
        } else {
            actions
        };
        match optimizer::export_admin_script(&self.report, &actions) {
            Ok(p) => {
                self.push_log(format!("Script Admin guardado en {}", p.display()));
                self.last_admin_script = Some(p.clone());
                if run_now {
                    match optimizer::run_script_elevated(&p) {
                        Ok(_) => {
                            self.push_log("Ventana de PowerShell elevada (UAC) iniciada.".into());
                            self.status_toast = Some(("Script Admin lanzado con UAC.".into(), true));
                        }
                        Err(e) => {
                            self.push_log(format!("Error lanzando UAC: {}", e));
                            self.status_toast = Some((format!("Error UAC: {}", e), false));
                        }
                    }
                } else {
                    self.status_toast = Some(("Script Admin exportado.".into(), true));
                }
            }
            Err(e) => {
                self.status_toast = Some((format!("Error: {}", e), false));
            }
        }
    }
}

impl eframe::App for ObssOptimizerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Top header bar
        egui::TopBottomPanel::top("topbar")
            .exact_height(64.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(18, 10))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(tex) = &self.logo_texture {
                        ui.image((tex.id(), Vec2::new(38.0, 38.0)));
                        ui.add_space(10.0);
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("OBSSOptimizer")
                                    .size(19.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            badge(ui, "SSuite", ACCENT);
                        });
                        ui.label(
                            RichText::new("Optimizador de OBS Studio y Windows para Stream / Multistream")
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if accent_button(ui, "Escanear ahora") {
                            self.rescan();
                        }
                        ui.add_space(10.0);
                        let score_color = score_color(self.report.score);
                        egui::Frame::new()
                            .fill(BG_CARD_ALT)
                            .corner_radius(CornerRadius::same(8))
                            .stroke(Stroke::new(1.0, score_color))
                            .inner_margin(Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("Score: {}/100", self.report.score))
                                        .strong()
                                        .color(score_color),
                                );
                            });
                        if self.report.hardware.obs_running {
                            ui.add_space(8.0);
                            badge(ui, "OBS ABIERTO", AMBER);
                        }
                        if self.report.hardware.is_admin {
                            ui.add_space(8.0);
                            badge(ui, "ADMIN", GREEN);
                        }
                    });
                });
            });

        // Bottom status bar
        if let Some((msg, ok)) = self.status_toast.clone() {
            egui::TopBottomPanel::bottom("statusbar")
                .exact_height(30.0)
                .frame(
                    egui::Frame::new()
                        .fill(BG_SIDEBAR)
                        .inner_margin(Margin::symmetric(16, 4))
                        .stroke(Stroke::new(1.0, BORDER)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(msg)
                                .size(12.0)
                                .color(if ok { GREEN } else { AMBER }),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Cerrar").clicked() {
                                self.status_toast = None;
                            }
                        });
                    });
                });
        }

        // Left Sidebar Navigation
        egui::SidePanel::left("sidebar")
            .exact_width(210.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(12, 16))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let pending_count = self
                    .report
                    .recommendations
                    .iter()
                    .filter(|r| !r.already_applied && r.action != RecAction::ManualHint)
                    .count();

                nav_item(ui, &mut self.tab, Tab::Summary, "Resumen y Escaneo", None);
                nav_item(
                    ui,
                    &mut self.tab,
                    Tab::Recommendations,
                    "Recomendaciones",
                    if pending_count > 0 {
                        Some(pending_count.to_string())
                    } else {
                        None
                    },
                );
                nav_item(
                    ui,
                    &mut self.tab,
                    Tab::SceneOptimizer,
                    "Optimizar Escenas",
                    Some("NUEVO".to_string()),
                );
                nav_item(ui, &mut self.tab, Tab::ObsSettings, "Ajustes de OBS", None);
                nav_item(ui, &mut self.tab, Tab::WindowsSettings, "Ajustes Windows", None);
                nav_item(
                    ui,
                    &mut self.tab,
                    Tab::MediaBackups,
                    "Multimedia y Respaldos",
                    None,
                );

                ui.add_space(20.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(RichText::new("PERFIL DETECTADO").size(10.0).color(TEXT_MUTED));
                ui.label(
                    RichText::new(if self.report.obs.active_profile.is_empty() {
                        "—"
                    } else {
                        &self.report.obs.active_profile
                    })
                    .size(12.5)
                    .color(TEXT_PRIMARY),
                );
                ui.add_space(6.0);
                ui.label(RichText::new("ESCENA ACTIVA").size(10.0).color(TEXT_MUTED));
                ui.label(
                    RichText::new(if self.report.obs.active_scene_collection.is_empty() {
                        "—"
                    } else {
                        &self.report.obs.active_scene_collection
                    })
                    .size(12.5)
                    .color(TEXT_PRIMARY),
                );
                ui.add_space(6.0);
                ui.label(RichText::new("EQUIPO").size(10.0).color(TEXT_MUTED));
                ui.label(
                    RichText::new(format!(
                        "{} hilos · {:.1} GB RAM",
                        self.report.hardware.logical_cpus,
                        self.report.hardware.total_ram_mb as f64 / 1024.0
                    ))
                    .size(12.0)
                    .color(TEXT_MUTED),
                );
                if self.report.hardware.is_low_end {
                    ui.add_space(4.0);
                    badge(ui, "MODO BAJOS RECURSOS", ACCENT);
                }
            });

        // Main content area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_APP)
                    .inner_margin(Margin::symmetric(22, 18)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| match self.tab {
                        Tab::Summary => self.render_summary(ui),
                        Tab::Recommendations => self.render_recommendations(ui),
                        Tab::SceneOptimizer => self.render_scene_optimizer(ui),
                        Tab::ObsSettings => self.render_obs_settings(ui),
                        Tab::WindowsSettings => self.render_windows_settings(ui),
                        Tab::MediaBackups => self.render_media_backups(ui),
                    });
            });
    }
}

impl ObssOptimizerApp {
    fn render_summary(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Resumen del sistema y OBS").size(20.0).strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new("Diagnóstico enfocado en máxima calidad y estabilidad para stream / multistream en equipos de bajos recursos.")
                .size(12.5)
                .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        for w in &self.report.warnings {
            egui::Frame::new()
                .fill(Color32::from_rgb(0x2D, 0x22, 0x16))
                .corner_radius(CornerRadius::same(8))
                .stroke(Stroke::new(1.0, AMBER))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.label(RichText::new(format!("⚠  {}", w)).color(AMBER).size(12.5));
                });
            ui.add_space(8.0);
        }

        // Top KPI cards
        ui.columns(4, |cols| {
            let pending = self
                .report
                .recommendations
                .iter()
                .filter(|r| !r.already_applied && r.action != RecAction::ManualHint)
                .count();
            let done = self
                .report
                .recommendations
                .iter()
                .filter(|r| r.already_applied && r.action != RecAction::ManualHint)
                .count();

            kpi_card(
                &mut cols[0],
                "Puntuación OBS",
                &format!("{} / 100", self.report.score),
                score_color(self.report.score),
                "Optimización aplicada",
            );
            kpi_card(
                &mut cols[1],
                "Ajustes pendientes",
                &pending.to_string(),
                if pending == 0 { GREEN } else { ACCENT },
                &format!("{} ya optimizados", done),
            );
            kpi_card(
                &mut cols[2],
                "RAM disponible",
                &format!("{:.1} GB", self.report.hardware.available_ram_mb as f64 / 1024.0),
                BLUE,
                &format!("de {:.1} GB totales", self.report.hardware.total_ram_mb as f64 / 1024.0),
            );
            let lag_total = self.report.logs.rendering_lag_frames + self.report.logs.encoding_lag_frames;
            kpi_card(
                &mut cols[3],
                "Lag último log",
                &format!("{} frames", lag_total),
                if lag_total == 0 { GREEN } else { AMBER },
                &format!("Audio buf máx: {} ms", self.report.logs.max_audio_buffering_ms),
            );
        });

        ui.add_space(16.0);

        // Estimated PC resource consumption card
        card(ui, |ui| {
            let est = &self.report.estimate;
            let level_col = match est.level_label.as_str() {
                "LIGERO" => GREEN,
                "MODERADO" => AMBER,
                _ => ACCENT,
            };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Consumo estimado del PC (en directo)")
                                .size(15.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        badge(ui, &est.level_label, level_col);
                    });
                    ui.label(
                        RichText::new(
                            "Cálculo aproximado según la configuración escaneada (encoder, lienzos, capturas, fuentes web, docks y multimedia).",
                        )
                        .size(11.5)
                        .color(TEXT_MUTED),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    badge(ui, &format!("Subida ~{:.1} Mbps", est.upload_mbps), BLUE);
                });
            });

            ui.add_space(10.0);

            ui.columns(3, |cols| {
                resource_bar(
                    &mut cols[0],
                    "CPU estimada",
                    &format!("~{:.1}% ({} hilos)", est.cpu_pct, self.report.hardware.logical_cpus),
                    (est.cpu_pct / 100.0).clamp(0.0, 1.0),
                    if est.cpu_pct >= 45.0 { ACCENT } else if est.cpu_pct >= 24.0 { AMBER } else { GREEN },
                );
                resource_bar(
                    &mut cols[1],
                    "RAM estimada",
                    &format!("~{} MB ({:.1}% del PC)", est.ram_mb, est.ram_pct_of_pc),
                    (est.ram_pct_of_pc / 100.0).clamp(0.0, 1.0),
                    if est.ram_pct_of_pc >= 28.0 { ACCENT } else if est.ram_pct_of_pc >= 15.0 { AMBER } else { BLUE },
                );
                resource_bar(
                    &mut cols[2],
                    "GPU / VRAM estimada",
                    &format!("~{:.0}% GPU · ~{} MB VRAM", est.gpu_pct, est.vram_mb),
                    (est.gpu_pct / 100.0).clamp(0.0, 1.0),
                    if est.gpu_pct >= 55.0 { ACCENT } else if est.gpu_pct >= 35.0 { AMBER } else { GREEN },
                );
            });

            if !est.breakdown.is_empty() {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(
                    RichText::new("DESGLOSE POR COMPONENTE")
                        .size(10.5)
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.add_space(4.0);
                for item in &est.breakdown {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&item.label).size(12.0).color(TEXT_PRIMARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "CPU ~{:.1}%  ·  RAM ~{} MB  ·  VRAM ~{} MB",
                                    item.cpu_pct, item.ram_mb, item.vram_mb
                                ))
                                .size(11.5)
                                .color(TEXT_MUTED),
                            );
                        });
                    });
                }
            }
        });

        ui.add_space(14.0);

        // Quick actions bar
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Acciones rápidas").size(15.0).strong().color(TEXT_PRIMARY));
                    ui.label(
                        RichText::new("Crea respaldo automático antes de modificar cualquier archivo de OBS.")
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, "Aplicar todas las recomendadas") {
                        self.apply_all_pending_recommended();
                    }
                    ui.add_space(8.0);
                    if subtle_button(ui, "Ejecutar script Admin (UAC)") {
                        self.export_and_optionally_run_admin(true);
                    }
                    ui.add_space(8.0);
                    if subtle_button(ui, "Ver recomendaciones") {
                        self.tab = Tab::Recommendations;
                    }
                });
            });
        });

        ui.add_space(14.0);

        // Two-column overview: Output Lock + Latest Log Audit
        ui.columns(2, |cols| {
            card(&mut cols[0], |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Salida de OBS (Protegida)").size(14.5).strong().color(TEXT_PRIMARY));
                    badge(ui, "SOLO LECTURA", GREEN);
                });
                ui.add_space(6.0);
                let out = &self.report.obs.output_summary;
                kv_row(ui, "Lienzo base", &out.base_res);
                kv_row(ui, "Resolución salida", &out.output_res);
                kv_row(ui, "FPS", &out.fps);
                kv_row(ui, "Modo / Encoder", &format!("{} · {}", out.output_mode, out.encoder));
                kv_row(ui, "Bitrate Horizontal", &out.bitrate_kbps);
                if out.vertical_enabled {
                    kv_row(ui, "Aitum Vertical", &format!("{} ({})", out.vertical_res, out.vertical_bitrate));
                    kv_row(
                        ui,
                        "Backtrack Vertical",
                        if self.report.obs.vertical_backtrack_enabled == Some(true) {
                            "Activado (3.er encoder)"
                        } else {
                            "Desactivado"
                        },
                    );
                }
            });

            card(&mut cols[1], |ui| {
                ui.label(RichText::new("Auditoría del último log").size(14.5).strong().color(TEXT_PRIMARY));
                ui.add_space(6.0);
                let log_name = self
                    .report
                    .logs
                    .latest_log
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("Sin logs encontrados");
                kv_row(ui, "Archivo", log_name);
                kv_row(
                    ui,
                    "Prioridad GPU D3D11",
                    if self.report.logs.d3d11_priority_failed {
                        "Falló (faltan permisos Admin)"
                    } else {
                        "OK / Sin fallo reportado"
                    },
                );
                kv_row(ui, "Rendering lag", &format!("{} frames", self.report.logs.rendering_lag_frames));
                kv_row(ui, "Encoding lag", &format!("{} frames", self.report.logs.encoding_lag_frames));
                kv_row(ui, "Audio buffering máx.", &format!("{} ms", self.report.logs.max_audio_buffering_ms));
                if let Some(sc) = &self.report.active_scene {
                    kv_row(
                        ui,
                        "Escena activa",
                        &format!("{} escenas · {} fuentes", sc.scene_count, sc.source_count),
                    );
                }
            });
        });

        ui.add_space(14.0);

        // Activity log
        card(ui, |ui| {
            ui.label(RichText::new("Registro de actividad").size(14.0).strong().color(TEXT_PRIMARY));
            ui.add_space(6.0);
            for line in self.activity_log.iter().take(10) {
                let col = if line.starts_with('✓') {
                    GREEN
                } else if line.starts_with('✗') {
                    ACCENT
                } else {
                    TEXT_MUTED
                };
                ui.label(RichText::new(line).size(12.0).color(col));
            }
        });
    }

    fn render_recommendations(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Recomendaciones de optimización").size(20.0).strong().color(TEXT_PRIMARY));
                ui.label(
                    RichText::new("Selecciona los ajustes que deseas aplicar. Los que requieren Administrador se exportan o lanzan vía UAC.")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if accent_button(ui, "Aplicar seleccionadas") {
                    let actions: Vec<RecAction> = self
                        .report
                        .recommendations
                        .iter()
                        .filter(|r| r.selected && !r.already_applied && r.action != RecAction::ManualHint)
                        .map(|r| r.action.clone())
                        .collect();
                    self.apply_actions(actions);
                }
                ui.add_space(6.0);
                if subtle_button(ui, "Marcar pendientes") {
                    for r in &mut self.report.recommendations {
                        r.selected = !r.already_applied && r.action != RecAction::ManualHint;
                    }
                }
            });
        });

        ui.add_space(10.0);

        // Filter bar
        ui.horizontal_wrapped(|ui| {
            for (f, label) in [
                (RecFilter::All, "Todas"),
                (RecFilter::PendingOnly, "Pendientes"),
                (RecFilter::ObsGlobal, "OBS Global"),
                (RecFilter::Escenas, "Escenas"),
                (RecFilter::Plugins, "Plugins"),
                (RecFilter::Multimedia, "Multimedia"),
                (RecFilter::Windows, "Windows"),
            ] {
                let selected = self.rec_filter == f;
                let btn = egui::Button::new(
                    RichText::new(label)
                        .size(12.0)
                        .color(if selected { Color32::WHITE } else { TEXT_MUTED }),
                )
                .fill(if selected { ACCENT_DARK } else { BG_CARD })
                .stroke(Stroke::new(1.0, if selected { ACCENT } else { BORDER }))
                .corner_radius(CornerRadius::same(14));
                if ui.add(btn).clicked() {
                    self.rec_filter = f;
                }
            }
        });

        ui.add_space(12.0);

        let mut deferred_apply: Option<Vec<RecAction>> = None;
        let mut deferred_remove_dock: Option<String> = None;
        let mut deferred_install_ffmpeg = false;
        let has_ffmpeg = self.report.hardware.ffmpeg_path.is_some();
        let docks_snapshot = self.report.obs.extra_browser_docks.clone();

        for rec in &mut self.report.recommendations {
            let show = match self.rec_filter {
                RecFilter::All => true,
                RecFilter::PendingOnly => !rec.already_applied,
                RecFilter::ObsGlobal => rec.category == RecCategory::ObsGlobal,
                RecFilter::Escenas => rec.category == RecCategory::Escenas,
                RecFilter::Plugins => rec.category == RecCategory::Plugins,
                RecFilter::Multimedia => rec.category == RecCategory::Multimedia,
                RecFilter::Windows => rec.category == RecCategory::Windows,
            };
            if !show {
                continue;
            }

            let sev_col = match rec.severity {
                Severity::Critico => ACCENT,
                Severity::Alto => AMBER,
                Severity::Medio => BLUE,
                Severity::Opcional => TEXT_MUTED,
            };

            egui::Frame::new()
                .fill(BG_CARD)
                .corner_radius(CornerRadius::same(10))
                .stroke(Stroke::new(
                    1.0,
                    if rec.already_applied {
                        Color32::from_rgb(0x21, 0x3A, 0x32)
                    } else {
                        BORDER
                    },
                ))
                .inner_margin(Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let interactive = !rec.already_applied
                            && !matches!(
                                rec.action,
                                RecAction::ManualHint | RecAction::ManageExtraBrowserDocks
                            );
                        if interactive {
                            ui.checkbox(&mut rec.selected, "");
                        } else if rec.already_applied {
                            ui.label(RichText::new("✓").size(16.0).strong().color(GREEN));
                        } else {
                            ui.label(RichText::new("⚙").size(15.0).color(BLUE));
                        }

                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(&rec.title).size(14.0).strong().color(TEXT_PRIMARY));
                                badge(ui, rec.severity.label(), sev_col);
                                badge(ui, rec.category.label(), BORDER);
                                if rec.requires_admin {
                                    badge(ui, "ADMIN", AMBER);
                                }
                                if rec.already_applied {
                                    badge(ui, "OPTIMIZADO", GREEN);
                                }
                            });
                            ui.add_space(3.0);
                            ui.label(RichText::new(&rec.description).size(12.0).color(TEXT_MUTED));
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!("Actual: {}", rec.current_value))
                                        .size(11.5)
                                        .color(if rec.already_applied { GREEN } else { AMBER }),
                                );
                                ui.label(RichText::new("→").size(11.5).color(TEXT_MUTED));
                                ui.label(
                                    RichText::new(format!("Objetivo: {}", rec.recommended_value))
                                        .size(11.5)
                                        .color(GREEN),
                                );
                                ui.label(RichText::new("·").color(TEXT_MUTED));
                                ui.label(RichText::new(&rec.impact).size(11.5).color(BLUE));
                            });

                            // Inline direct actions per recommendation
                            if !rec.already_applied {
                                match &rec.action {
                                    RecAction::OptimizeHeavyMedia => {
                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            if has_ffmpeg {
                                                if accent_button(ui, "Optimizar videos ahora (30 fps)") {
                                                    deferred_apply = Some(vec![RecAction::OptimizeHeavyMedia]);
                                                }
                                            } else if subtle_button(ui, "Instalar FFmpeg (winget)") {
                                                deferred_install_ffmpeg = true;
                                            }
                                        });
                                    }
                                    RecAction::ManageExtraBrowserDocks => {
                                        ui.add_space(6.0);
                                        ui.horizontal_wrapped(|ui| {
                                            for dock in &docks_snapshot {
                                                egui::Frame::new()
                                                    .fill(BG_CARD_ALT)
                                                    .corner_radius(CornerRadius::same(6))
                                                    .stroke(Stroke::new(1.0, BORDER))
                                                    .inner_margin(Margin::symmetric(8, 4))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.label(
                                                                RichText::new(dock)
                                                                    .size(11.5)
                                                                    .color(TEXT_PRIMARY),
                                                            );
                                                            if ui
                                                                .small_button(
                                                                    RichText::new("✕ Quitar")
                                                                        .color(ACCENT)
                                                                        .size(11.0),
                                                                )
                                                                .clicked()
                                                            {
                                                                deferred_remove_dock = Some(dock.clone());
                                                            }
                                                        });
                                                    });
                                            }
                                        });
                                    }
                                    action if rec.requires_admin => {
                                        ui.add_space(6.0);
                                        if subtle_button(ui, "Aplicar ahora (UAC)") {
                                            deferred_apply = Some(vec![action.clone()]);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        });
                    });
                });
            ui.add_space(8.0);
        }

        if let Some(actions) = deferred_apply {
            self.apply_actions(actions);
        }
        if let Some(dock_title) = deferred_remove_dock {
            match optimizer::remove_extra_browser_dock(&self.report, &dock_title) {
                Ok(msg) => {
                    self.push_log(msg.clone());
                    self.status_toast = Some((msg, true));
                    self.rescan();
                }
                Err(e) => {
                    self.push_log(format!("✗ {}", e));
                    self.status_toast = Some((e, false));
                }
            }
        }
        if deferred_install_ffmpeg {
            match optimizer::install_ffmpeg_winget() {
                Ok(_) => {
                    self.push_log("Ventana de instalación de FFmpeg (winget) iniciada.".into());
                    self.status_toast = Some((
                        "Instalando FFmpeg... Pulsa 'Escanear ahora' al terminar.".into(),
                        true,
                    ));
                }
                Err(e) => {
                    self.push_log(format!("✗ Error iniciando winget: {}", e));
                    self.status_toast = Some((e, false));
                }
            }
        }
    }

    fn render_scene_optimizer(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Optimizador completo de escenas")
                .size(20.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.label(
            RichText::new(
                "Optimiza resoluciones, FPS, formatos, peso y compresión de todas las fuentes de tu colección. Puedes sobreescribirla (con respaldo) o crear una nueva copia.",
            )
            .size(12.0)
            .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        // Destino y alcance
        card(ui, |ui| {
            ui.label(
                RichText::new("1. Destino y colección de escenas")
                    .size(14.5)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(8.0);

            ui.radio_value(
                &mut self.scene_opt.target_mode,
                SceneOptTarget::CreateNewCopy,
                "Crear nueva colección de escenas (mantiene la original intacta)",
            );
            if self.scene_opt.target_mode == SceneOptTarget::CreateNewCopy {
                ui.horizontal(|ui| {
                    ui.add_space(22.0);
                    ui.label(RichText::new("Sufijo del nombre:").size(12.0).color(TEXT_MUTED));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.scene_opt.copy_suffix)
                            .desired_width(200.0),
                    );
                });
            }
            ui.radio_value(
                &mut self.scene_opt.target_mode,
                SceneOptTarget::OverwriteCurrent,
                "Sobreescribir la colección analizada (crea respaldo automático antes)",
            );

            ui.add_space(8.0);
            ui.checkbox(
                &mut self.scene_opt.optimize_all_collections,
                format!(
                    "Aplicar a TODAS las colecciones de escenas encontradas ({})",
                    self.report.scenes.len()
                ),
            );
            if !self.scene_opt.optimize_all_collections && !self.report.scenes.is_empty() {
                let selected_name = self
                    .report
                    .scenes
                    .get(self.scene_opt.selected_collection_idx)
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| "—".into());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Colección:").size(12.0).color(TEXT_MUTED));
                    egui::ComboBox::from_id_salt("scene_coll_combo")
                        .selected_text(selected_name)
                        .show_ui(ui, |ui| {
                            for (idx, sc) in self.report.scenes.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.scene_opt.selected_collection_idx,
                                    idx,
                                    format!("{} ({} fuentes)", sc.name, sc.source_count),
                                );
                            }
                        });
                });
            }
        });

        ui.add_space(12.0);

        // Opciones de fuentes
        ui.columns(2, |cols| {
            card(&mut cols[0], |ui| {
                ui.label(
                    RichText::new("2. Capturas y navegadores")
                        .size(14.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(6.0);
                ui.checkbox(
                    &mut self.scene_opt.deactivate_captures,
                    "Desactivar capturadoras/webcams al ocultarse",
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Resolución captura/cam:").size(12.0).color(TEXT_MUTED));
                    egui::ComboBox::from_id_salt("cap_res_combo")
                        .selected_text(self.scene_opt.capture_res_preset.label())
                        .show_ui(ui, |ui| {
                            for p in [
                                MaxResPreset::KeepOriginal,
                                MaxResPreset::P720,
                                MaxResPreset::P540,
                                MaxResPreset::P480,
                            ] {
                                ui.selectable_value(
                                    &mut self.scene_opt.capture_res_preset,
                                    p,
                                    p.label(),
                                );
                            }
                        });
                });
                ui.add_space(6.0);
                ui.checkbox(
                    &mut self.scene_opt.shutdown_browsers,
                    "Apagar fuentes de navegador al ocultarse",
                );
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut self.scene_opt.cap_browser_fps,
                        "Limitar FPS navegador:",
                    );
                    ui.add(
                        egui::DragValue::new(&mut self.scene_opt.browser_fps_cap)
                            .range(15..=60)
                            .suffix(" fps"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Resolución máx. web:").size(12.0).color(TEXT_MUTED));
                    egui::ComboBox::from_id_salt("br_res_combo")
                        .selected_text(self.scene_opt.browser_res_preset.label())
                        .show_ui(ui, |ui| {
                            for p in [
                                MaxResPreset::KeepOriginal,
                                MaxResPreset::P720,
                                MaxResPreset::P540,
                                MaxResPreset::P480,
                            ] {
                                ui.selectable_value(
                                    &mut self.scene_opt.browser_res_preset,
                                    p,
                                    p.label(),
                                );
                            }
                        });
                });
            });

            card(&mut cols[1], |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("3. Videos, WebM e imágenes")
                            .size(14.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    if self.report.hardware.ffmpeg_path.is_some() {
                        badge(ui, "FFMPEG OK", GREEN);
                    } else {
                        badge(ui, "SIN FFMPEG", AMBER);
                    }
                });
                ui.add_space(6.0);
                ui.checkbox(
                    &mut self.scene_opt.close_inactive_media,
                    "Cerrar fuentes multimedia al ocultarse (close_when_inactive)",
                );
                ui.checkbox(
                    &mut self.scene_opt.recompress_videos_ffmpeg,
                    "Recomprimir videos/WebM (H.264 faststart / VP8 alfa)",
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("FPS:").size(12.0).color(TEXT_MUTED));
                    ui.add(
                        egui::DragValue::new(&mut self.scene_opt.video_target_fps)
                            .range(15..=60)
                            .suffix(" fps"),
                    );
                    ui.label(RichText::new("CRF:").size(12.0).color(TEXT_MUTED));
                    ui.add(
                        egui::DragValue::new(&mut self.scene_opt.video_crf)
                            .range(18..=36),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Resolución máx. video:").size(12.0).color(TEXT_MUTED));
                    egui::ComboBox::from_id_salt("vid_res_combo")
                        .selected_text(self.scene_opt.video_max_res.label())
                        .show_ui(ui, |ui| {
                            for p in [
                                MaxResPreset::KeepOriginal,
                                MaxResPreset::P720,
                                MaxResPreset::P540,
                                MaxResPreset::P480,
                            ] {
                                ui.selectable_value(
                                    &mut self.scene_opt.video_max_res,
                                    p,
                                    p.label(),
                                );
                            }
                        });
                });
                ui.add_space(6.0);
                ui.checkbox(
                    &mut self.scene_opt.recompress_images,
                    "Optimizar imágenes pesadas (PNG/JPG/BMP → PNG/JPG)",
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Ancho máx:").size(12.0).color(TEXT_MUTED));
                    ui.add(
                        egui::DragValue::new(&mut self.scene_opt.image_max_width)
                            .range(320..=3840)
                            .suffix(" px"),
                    );
                    ui.label(RichText::new("Desde:").size(12.0).color(TEXT_MUTED));
                    ui.add(
                        egui::DragValue::new(&mut self.scene_opt.image_min_kb)
                            .range(50..=10000)
                            .suffix(" KB"),
                    );
                });
            });
        });

        ui.add_space(12.0);

        // Action button
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let preview_name = if self.scene_opt.target_mode == SceneOptTarget::CreateNewCopy {
                    let base = self
                        .report
                        .scenes
                        .get(self.scene_opt.selected_collection_idx)
                        .map(|s| s.name.as_str())
                        .unwrap_or("Escena");
                    format!("Nueva colección: {}{}", base, self.scene_opt.copy_suffix)
                } else {
                    "Se sobreescribirá la colección actual (con respaldo automático).".into()
                };
                ui.vertical(|ui| {
                    ui.label(RichText::new(preview_name).size(13.5).strong().color(TEXT_PRIMARY));
                    ui.label(
                        RichText::new(
                            "Las imágenes se optimizan de forma nativa en Windows; los videos requieren FFmpeg si está instalado.",
                        )
                        .size(11.5)
                        .color(TEXT_MUTED),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, "Optimizar escena(s) ahora") {
                        let logs =
                            optimizer::optimize_scene_collections(&self.report, &self.scene_opt);
                        let summary = logs
                            .last()
                            .cloned()
                            .unwrap_or_else(|| "Proceso completado.".into());
                        for l in logs {
                            self.push_log(l);
                        }
                        self.rescan();
                        self.status_toast = Some((summary, true));
                    }
                });
            });
        });

        ui.add_space(12.0);

        // Recent activity log for immediate feedback
        card(ui, |ui| {
            ui.label(
                RichText::new("Resultado reciente")
                    .size(14.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(4.0);
            for line in self.activity_log.iter().take(12) {
                let col = if line.starts_with('✓') {
                    GREEN
                } else if line.starts_with('✗') {
                    ACCENT
                } else {
                    TEXT_MUTED
                };
                ui.label(RichText::new(line).size(12.0).color(col));
            }
        });
    }

    fn render_obs_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Ajustes propios de OBS Studio").size(20.0).strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new("Configura parámetros globales, plugins y fuentes de la escena activa sin alterar tu configuración de salida.")
                .size(12.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        card(ui, |ui| {
            ui.label(RichText::new("Parámetros globales (user.ini / global.ini / Aitum Vertical)").size(14.5).strong().color(TEXT_PRIMARY));
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Prioridad de proceso OBS:").color(TEXT_PRIMARY));
                egui::ComboBox::from_id_salt("prio_combo")
                    .selected_text(&self.tuning.process_priority)
                    .show_ui(ui, |ui| {
                        for p in ["High", "AboveNormal", "Normal", "BelowNormal"] {
                            ui.selectable_value(&mut self.tuning.process_priority, p.to_string(), p);
                        }
                    });
            });
            ui.checkbox(
                &mut self.tuning.browser_hw_accel,
                "Aceleración por hardware en fuentes de navegador (desactivar para liberar VRAM)",
            );
            ui.checkbox(
                &mut self.tuning.save_projectors,
                "Guardar proyectores en ventana al cerrar OBS (SaveProjectors)",
            );
            if self.report.obs.vertical_config_path.is_some() {
                ui.checkbox(
                    &mut self.tuning.vertical_backtrack,
                    "Aitum Vertical Backtrack (3.er encoder continuo para clips)",
                );
            }
            ui.add_space(8.0);
            if accent_button(ui, "Guardar ajustes globales de OBS") {
                let logs = optimizer::apply_manual_obs_tuning(&self.report, &self.tuning);
                for l in logs {
                    self.push_log(l);
                }
                self.rescan();
                self.status_toast = Some(("Ajustes globales de OBS guardados.".into(), true));
            }
        });

        ui.add_space(12.0);

        // Scene sources table
        if let Some(sc) = self.report.active_scene.clone() {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Dispositivos de captura / Webcams ({})", sc.capture_sources.len()))
                            .size(14.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if subtle_button(ui, "Desactivar todos al ocultarse") {
                            self.apply_actions(vec![RecAction::DeactivateCaptureDevicesWhenHidden]);
                        }
                    });
                });
                ui.add_space(6.0);
                for cap in &sc.capture_sources {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&cap.name).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new(format!("{} · {}", cap.resolution, cap.fps_hint)).size(12.0).color(TEXT_MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if cap.deactivate_when_not_showing {
                                badge(ui, "SE DESACTIVA OCULTA", GREEN);
                            } else {
                                badge(ui, "SIEMPRE ACTIVA", AMBER);
                            }
                        });
                    });
                    ui.separator();
                }
            });

            ui.add_space(12.0);

            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Fuentes de navegador ({})", sc.browser_sources.len()))
                            .size(14.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if subtle_button(ui, "Limitar a 30 fps + shutdown") {
                            self.apply_actions(vec![
                                RecAction::ShutdownBrowserSourcesWhenHidden,
                                RecAction::CapBrowserSourcesFps(self.tuning.browser_fps_cap),
                            ]);
                        }
                        ui.add(egui::DragValue::new(&mut self.tuning.browser_fps_cap).range(15..=60).suffix(" fps"));
                    });
                });
                ui.add_space(6.0);
                for br in &sc.browser_sources {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&br.name).strong().color(TEXT_PRIMARY));
                        ui.label(
                            RichText::new(format!(
                                "{}×{} · {} fps",
                                br.width,
                                br.height,
                                if br.fps_custom { br.fps } else { 30 }
                            ))
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if br.shutdown {
                                badge(ui, "SHUTDOWN OK", GREEN);
                            } else {
                                badge(ui, "ACTIVA OCULTA", AMBER);
                            }
                        });
                    });
                    ui.separator();
                }
            });
        }
    }

    fn render_windows_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Ajustes de Windows que afectan a OBS").size(20.0).strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new("Exclusivamente los parámetros de Windows que impactan directamente el rendimiento, red, GPU y estabilidad de OBS.")
                .size(12.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(12.0);

        card(ui, |ui| {
            ui.label(RichText::new("Ajustes de usuario (HKCU — sin requerir Admin)").size(14.5).strong().color(TEXT_PRIMARY));
            ui.add_space(6.0);
            win_row(
                ui,
                "Ejecutar OBS como Administrador (D3D11 GPU priority)",
                self.report.windows.obs_run_as_admin,
                if self.report.windows.obs_run_as_admin { "RUNASADMIN" } else { "No activo" },
            );
            win_row(
                ui,
                "Windows Game DVR / AppCapture",
                self.report.windows.game_dvr_enabled == Some(false),
                match self.report.windows.game_dvr_enabled {
                    Some(false) => "Desactivado",
                    Some(true) => "Activado",
                    None => "No definido",
                },
            );
            ui.add_space(8.0);
            if accent_button(ui, "Aplicar ajustes HKCU para OBS") {
                self.apply_actions(vec![RecAction::EnableObsRunAsAdmin, RecAction::DisableGameDvr]);
            }
        });

        ui.add_space(12.0);

        card(ui, |ui| {
            ui.label(RichText::new("Ajustes de sistema (requieren Administrador)").size(14.5).strong().color(TEXT_PRIMARY));
            ui.add_space(6.0);
            win_row(
                ui,
                "MMCSS NetworkThrottlingIndex = 0xFFFFFFFF & SystemResponsiveness = 10",
                self.report.windows.network_throttling_index == Some(0xFFFF_FFFF),
                &self
                    .report
                    .windows
                    .network_throttling_index
                    .map(|v| format!("0x{:X}", v))
                    .unwrap_or_else(|| "N/D".into()),
            );
            win_row(
                ui,
                "Suspensión selectiva USB desactivada",
                self.report.windows.usb_selective_suspend_ac == Some(0),
                match self.report.windows.usb_selective_suspend_ac {
                    Some(0) => "Desactivada",
                    Some(1) => "Activada",
                    _ => "No verificado",
                },
            );
            win_row(
                ui,
                "Exclusión en Windows Defender (obs64.exe)",
                self.report.windows.defender_obs_excluded == Some(true),
                match self.report.windows.defender_obs_excluded {
                    Some(true) => "Excluido (verificado)",
                    Some(false) => "No excluido",
                    None => "Sin verificar (UAC)",
                },
            );
            win_row(
                ui,
                "Pagefile recomendado (4096–8192 MB)",
                self.report.windows.pagefile_mb_min.map(|m| m >= 2048).unwrap_or(true),
                &match (self.report.windows.pagefile_mb_min, self.report.windows.pagefile_mb_max) {
                    (Some(a), Some(b)) => format!("{} – {} MB", a, b),
                    _ => "Sistema".into(),
                },
            );

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if accent_button(ui, "Ejecutar ajustes Admin ahora (UAC)") {
                    self.export_and_optionally_run_admin(true);
                }
                ui.add_space(8.0);
                if subtle_button(ui, "Solo exportar script .ps1") {
                    self.export_and_optionally_run_admin(false);
                }
            });
            if let Some(p) = &self.last_admin_script {
                ui.add_space(4.0);
                ui.label(RichText::new(format!("Último script: {}", p.display())).size(11.5).color(TEXT_MUTED));
            }
        });
    }

    fn render_media_backups(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Multimedia y Respaldos").size(20.0).strong().color(TEXT_PRIMARY));
        ui.add_space(10.0);

        // Media assets
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Archivos multimedia en escena activa").size(14.5).strong().color(TEXT_PRIMARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.report.hardware.ffmpeg_path.is_some() {
                        badge(ui, "FFMPEG DETECTADO", GREEN);
                    } else {
                        badge(ui, "FFMPEG NO ENCONTRADO", AMBER);
                    }
                    ui.add(egui::DragValue::new(&mut self.media_target_fps).range(24..=60).suffix(" fps"));
                });
            });
            ui.add_space(6.0);
            if let Some(sc) = self.report.active_scene.clone() {
                if sc.media_sources.is_empty() {
                    ui.label(RichText::new("No hay fuentes ffmpeg_source locales en la escena activa.").color(TEXT_MUTED));
                } else {
                    for m in &sc.media_sources {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&m.name).strong().color(TEXT_PRIMARY));
                            ui.label(
                                RichText::new(format!(
                                    "{} KB{}",
                                    m.size_kb,
                                    if m.is_webm { " · WebM" } else { "" }
                                ))
                                .size(12.0)
                                .color(if m.size_kb > 1500 || m.is_webm { AMBER } else { TEXT_MUTED }),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let Some(ff) = self.report.hardware.ffmpeg_path.clone() {
                                    if m.exists && subtle_button(ui, "Optimizar") {
                                        match optimizer::optimize_media_file_ffmpeg(&ff, &m.file_path, self.media_target_fps) {
                                            Ok(msg) => {
                                                self.push_log(format!("{}: {}", m.name, msg));
                                                self.status_toast = Some((msg, true));
                                                self.rescan();
                                            }
                                            Err(e) => {
                                                self.push_log(format!("✗ {}: {}", m.name, e));
                                                self.status_toast = Some((e, false));
                                            }
                                        }
                                    }
                                }
                            });
                        });
                        ui.separator();
                    }
                }
            }
        });

        ui.add_space(14.0);

        // Backups manager
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Respaldos de configuración OBS").size(14.5).strong().color(TEXT_PRIMARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, "Crear respaldo ahora") {
                        match optimizer::create_backup(&self.report) {
                            Ok(dir) => {
                                self.push_log(format!("✓ Respaldo manual creado: {}", dir.display()));
                                self.backups = optimizer::list_backups();
                                self.status_toast = Some(("Respaldo creado.".into(), true));
                            }
                            Err(e) => {
                                self.status_toast = Some((e, false));
                            }
                        }
                    }
                });
            });
            ui.add_space(6.0);
            if self.backups.is_empty() {
                ui.label(RichText::new("Aún no hay respaldos creados por OBSSOptimizer.").color(TEXT_MUTED));
            } else {
                let list = self.backups.clone();
                for b in list {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&b.name).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new(format!("{} archivos", b.file_count)).size(12.0).color(TEXT_MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if subtle_button(ui, "Restaurar") {
                                match optimizer::restore_backup(&b) {
                                    Ok(msg) => {
                                        self.push_log(format!("✓ {}", msg));
                                        self.status_toast = Some((msg, true));
                                        self.rescan();
                                    }
                                    Err(e) => {
                                        self.push_log(format!("✗ {}", e));
                                        self.status_toast = Some((e, false));
                                    }
                                }
                            }
                        });
                    });
                    ui.separator();
                }
            }
        });
    }
}

fn sync_tuning_from_report(r: &ScanReport) -> TuningSettings {
    TuningSettings {
        process_priority: if r.obs.process_priority.is_empty() {
            "High".into()
        } else {
            r.obs.process_priority.clone()
        },
        browser_hw_accel: r.obs.browser_hw_accel.unwrap_or(false),
        save_projectors: r.obs.save_projectors.unwrap_or(true),
        vertical_backtrack: r.obs.vertical_backtrack_enabled.unwrap_or(false),
        browser_fps_cap: 30,
        unlock_output_info: false,
        win_run_as_admin: r.windows.obs_run_as_admin,
        win_game_dvr_off: r.windows.game_dvr_enabled == Some(false),
        win_mmcss_optimize: r.windows.network_throttling_index == Some(0xFFFF_FFFF),
        win_system_responsiveness: r.windows.system_responsiveness.unwrap_or(10),
        win_usb_suspend_off: r.windows.usb_selective_suspend_ac == Some(0),
        win_defender_exclusions: r.windows.defender_obs_excluded == Some(true),
    }
}

fn apply_ssuite_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_APP;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = BG_SIDEBAR;
    visuals.selection.bg_fill = ACCENT_DARK;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.inactive.bg_fill = BG_CARD_ALT;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x28, 0x28, 0x36);
    visuals.widgets.active.bg_fill = ACCENT_DARK;
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
    ctx.set_visuals(visuals);
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let img = eframe::icon_data::from_png_bytes(ICON_PNG).ok()?;
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        [img.width as usize, img.height as usize],
        &img.rgba,
    );
    Some(ctx.load_texture("obss_logo", color_image, egui::TextureOptions::LINEAR))
}

fn score_color(score: u32) -> Color32 {
    if score >= 85 {
        GREEN
    } else if score >= 55 {
        AMBER
    } else {
        ACCENT
    }
}

fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.linear_multiply(0.16))
        .corner_radius(CornerRadius::same(5))
        .stroke(Stroke::new(1.0, color.linear_multiply(0.55)))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.0).strong().color(if color == BORDER { TEXT_MUTED } else { color }));
        });
}

fn nav_item(ui: &mut egui::Ui, active: &mut Tab, target: Tab, label: &str, pill: Option<String>) {
    let is_active = *active == target;
    let fill = if is_active {
        ACCENT_DARK.linear_multiply(0.35)
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if is_active {
        Stroke::new(1.0, ACCENT)
    } else {
        Stroke::NONE
    };
    let resp = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(label)
                        .size(13.0)
                        .strong()
                        .color(if is_active { Color32::WHITE } else { TEXT_MUTED }),
                );
                if let Some(p) = pill {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        badge(ui, &p, ACCENT);
                    });
                }
            });
        })
        .response;
    if ui.interact(resp.rect, ui.id().with(label), egui::Sense::click()).clicked() {
        *active = target;
    }
}

fn card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(BG_CARD)
        .corner_radius(CornerRadius::same(10))
        .stroke(Stroke::new(1.0, BORDER))
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, add_contents);
}

fn kpi_card(ui: &mut egui::Ui, title: &str, value: &str, color: Color32, sub: &str) {
    card(ui, |ui| {
        ui.label(RichText::new(title).size(11.5).color(TEXT_MUTED));
        ui.add_space(4.0);
        ui.label(RichText::new(value).size(22.0).strong().color(color));
        ui.add_space(2.0);
        ui.label(RichText::new(sub).size(11.0).color(TEXT_MUTED));
    });
}

fn resource_bar(ui: &mut egui::Ui, label: &str, value: &str, fraction: f32, color: Color32) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).size(11.5).strong().color(TEXT_PRIMARY));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(value).size(11.0).color(color));
            });
        });
        ui.add_space(3.0);
        let bar = egui::ProgressBar::new(fraction)
            .fill(color)
            .desired_height(8.0)
            .corner_radius(CornerRadius::same(4));
        ui.add(bar);
    });
}

fn kv_row(ui: &mut egui::Ui, k: &str, v: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(k).size(12.0).color(TEXT_MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(v).size(12.0).color(TEXT_PRIMARY));
        });
    });
}

fn win_row(ui: &mut egui::Ui, label: &str, ok: bool, detail: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(if ok { "✓" } else { "•" }).color(if ok { GREEN } else { AMBER }).strong());
        ui.label(RichText::new(label).size(12.5).color(TEXT_PRIMARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            badge(ui, detail, if ok { GREEN } else { AMBER });
        });
    });
    ui.separator();
}

fn accent_button(ui: &mut egui::Ui, text: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(text).size(12.5).strong().color(Color32::WHITE))
            .fill(ACCENT_DARK)
            .stroke(Stroke::new(1.0, ACCENT))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 30.0)),
    )
    .clicked()
}

fn subtle_button(ui: &mut egui::Ui, text: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(text).size(12.0).color(TEXT_PRIMARY))
            .fill(BG_CARD_ALT)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 28.0)),
    )
    .clicked()
}
