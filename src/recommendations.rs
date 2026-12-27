use crate::models::*;

pub fn build_recommendations(report: &ScanReport) -> (Vec<Recommendation>, u32) {
    let mut recs = Vec::new();

    // 1. OBS Process Priority = High
    let prio_ok = report.obs.process_priority.eq_ignore_ascii_case("High");
    recs.push(Recommendation {
        id: "obs_priority_high".into(),
        title: "Prioridad de proceso de OBS en Alta (High)".into(),
        description: "Prioriza el hilo de composición y codificación de OBS frente a apps en segundo plano durante directo y multistream.".into(),
        category: RecCategory::ObsGlobal,
        severity: Severity::Alto,
        current_value: report.obs.process_priority.clone(),
        recommended_value: "High".into(),
        impact: "Menos caídas de FPS y menor encoding lag".into(),
        requires_admin: false,
        already_applied: prio_ok,
        selected: !prio_ok,
        action: RecAction::SetObsProcessPriorityHigh,
    });

    // 2. Disable Browser Source HW Acceleration
    let hw_off = report.obs.browser_hw_accel == Some(false);
    recs.push(Recommendation {
        id: "obs_browser_hw_accel_off".into(),
        title: "Desactivar aceleración por hardware del navegador (CEF)".into(),
        description: "Evita que las fuentes de navegador y docks Chromium compitan por la VRAM y GPU con el compositor D3D11 y los encoders.".into(),
        category: RecCategory::ObsGlobal,
        severity: Severity::Critico,
        current_value: match report.obs.browser_hw_accel {
            Some(true) => "Activado".into(),
            Some(false) => "Desactivado".into(),
            None => "Activado (por defecto)".into(),
        },
        recommended_value: "Desactivado (false)".into(),
        impact: "Libera VRAM crítica en GPUs integradas (512 MB–2 GB)".into(),
        requires_admin: false,
        already_applied: hw_off,
        selected: !hw_off,
        action: RecAction::DisableBrowserHwAccel,
    });

    // 3. Save Projectors = true
    let save_proj = report.obs.save_projectors == Some(true);
    recs.push(Recommendation {
        id: "obs_save_projectors".into(),
        title: "Guardar proyectores en ventana automáticamente".into(),
        description: "Permite usar un Proyector en ventana de una fuente de alertas en lugar de duplicarla con otro dock de navegador Chromium.".into(),
        category: RecCategory::ObsGlobal,
        severity: Severity::Medio,
        current_value: match report.obs.save_projectors {
            Some(true) => "Activado".into(),
            _ => "Desactivado".into(),
        },
        recommended_value: "Activado (true)".into(),
        impact: "Ahorra 1 instancia extra de Chromium si usas alertas en pantalla".into(),
        requires_admin: false,
        already_applied: save_proj,
        selected: !save_proj,
        action: RecAction::EnableSaveProjectors,
    });

    // 4. Aitum Vertical Backtrack
    if report.obs.vertical_config_path.is_some() {
        let bt_off = report.obs.vertical_backtrack_enabled == Some(false);
        recs.push(Recommendation {
            id: "vertical_backtrack_off".into(),
            title: "Desactivar Backtrack continuo en Aitum Vertical".into(),
            description: "Cuando Backtrack está activo, OBS codifica un 3.er flujo de video continuo en segundo plano para clips rápidos, aumentando la carga de GPU/VRAM.".into(),
            category: RecCategory::Plugins,
            severity: Severity::Critico,
            current_value: match report.obs.vertical_backtrack_enabled {
                Some(true) => "Activado (3.er encoder)".into(),
                Some(false) => "Desactivado".into(),
                None => "Desconocido".into(),
            },
            recommended_value: "Desactivado (false)".into(),
            impact: "Elimina un encoder entero en multistream y evita crashes al cerrar".into(),
            requires_admin: false,
            already_applied: bt_off,
            selected: !bt_off,
            action: RecAction::DisableVerticalBacktrack,
        });
    }

    // 5. Legacy win-capture-audio module
    if let Some(enabled) = report.obs.win_capture_audio_module_enabled {
        let active_legacy_sources = report
            .active_scene
            .as_ref()
            .map(|s| s.legacy_win_capture_audio_sources.len())
            .unwrap_or(0);
        recs.push(Recommendation {
            id: "disable_win_capture_audio".into(),
            title: "Deshabilitar plugin heredado win-capture-audio".into(),
            description: "OBS 30+ incluye captura nativa de audio por aplicación (wasapi_process_output_capture), más ligera y estable que el plugin antiguo.".into(),
            category: RecCategory::Plugins,
            severity: Severity::Medio,
            current_value: if enabled {
                format!("Habilitado ({} fuentes legacy)", active_legacy_sources)
            } else {
                "Deshabilitado".into()
            },
            recommended_value: "Deshabilitado".into(),
            impact: "Menor overhead de audio y menos conflictos al actualizar OBS".into(),
            requires_admin: false,
            already_applied: !enabled,
            selected: enabled && active_legacy_sources == 0,
            action: RecAction::DisableLegacyWinCaptureAudioModule,
        });
    }

    // 6. Duplicate / stale plugin files
    let dup_count = report.plugins.duplicate_files.len() + report.plugins.stale_old_files.len();
    recs.push(Recommendation {
        id: "clean_duplicate_plugins".into(),
        title: "Limpiar plugins duplicados y archivos .old".into(),
        description: "Elimina DLLs duplicadas (p. ej. vertical-canvas en Program Files cuando ya existe en ProgramData) y respaldos .old innecesarios.".into(),
        category: RecCategory::Plugins,
        severity: Severity::Medio,
        current_value: if dup_count == 0 {
            "Limpio (0 archivos)".into()
        } else {
            format!("{} archivo(s) detectado(s)", dup_count)
        },
        recommended_value: "0 duplicados / 0 .old".into(),
        impact: "Inicio más limpio y menos warnings en el log de OBS".into(),
        requires_admin: true,
        already_applied: dup_count == 0,
        selected: dup_count > 0,
        action: RecAction::RemoveDuplicatePluginFiles,
    });

    // 7. Capture devices deactivate_when_not_showing
    if let Some(scene) = &report.active_scene {
        let total_cap = scene.capture_sources.len();
        let unopt_cap = scene
            .capture_sources
            .iter()
            .filter(|c| !c.deactivate_when_not_showing)
            .count();
        if total_cap > 0 {
            recs.push(Recommendation {
                id: "capture_deactivate_hidden".into(),
                title: "Desactivar capturadoras/webcams cuando no se muestren".into(),
                description: "Activa deactivate_when_not_showing en dispositivos dshow_input para liberar USB, CPU y eliminar picos de audio buffering en escenas sin juego/cámara.".into(),
                category: RecCategory::Escenas,
                severity: Severity::Critico,
                current_value: format!("{}/{} sin desactivación automática", unopt_cap, total_cap),
                recommended_value: format!("{}/{} optimizados", total_cap, total_cap),
                impact: "Evita buffering de audio (hasta 874 ms) y libera ancho de banda USB".into(),
                requires_admin: false,
                already_applied: unopt_cap == 0,
                selected: unopt_cap > 0,
                action: RecAction::DeactivateCaptureDevicesWhenHidden,
            });
        }

        // 8. Browser sources shutdown when not visible
        let total_br = scene.browser_sources.len();
        let unopt_br_shut = scene.browser_sources.iter().filter(|b| !b.shutdown).count();
        if total_br > 0 {
            recs.push(Recommendation {
                id: "browser_shutdown_hidden".into(),
                title: "Apagar fuentes de navegador al ocultarse".into(),
                description: "Cierra las instancias CEF de alertas/widgets mientras no están visibles en la escena actual.".into(),
                category: RecCategory::Escenas,
                severity: Severity::Alto,
                current_value: format!("{}/{} permanecen activas ocultas", unopt_br_shut, total_br),
                recommended_value: "Todas con shutdown: true".into(),
                impact: "Ahorra RAM y ciclos de CPU en segundo plano".into(),
                requires_admin: false,
                already_applied: unopt_br_shut == 0,
                selected: unopt_br_shut > 0,
                action: RecAction::ShutdownBrowserSourcesWhenHidden,
            });

            let high_fps_br = scene
                .browser_sources
                .iter()
                .filter(|b| b.fps_custom && b.fps > 30)
                .count();
            recs.push(Recommendation {
                id: "browser_cap_30fps".into(),
                title: "Limitar FPS de fuentes de navegador a 30 fps".into(),
                description: "La mayoría de alertas, chats y overlays web no necesitan 60 fps para verse fluidos.".into(),
                category: RecCategory::Escenas,
                severity: Severity::Medio,
                current_value: if high_fps_br == 0 {
                    "Ninguna supera 30 fps custom".into()
                } else {
                    format!("{} fuente(s) > 30 fps", high_fps_br)
                },
                recommended_value: "≤ 30 fps".into(),
                impact: "Reduce a la mitad el costo de renderizado web en CPU".into(),
                requires_admin: false,
                already_applied: high_fps_br == 0,
                selected: high_fps_br > 0,
                action: RecAction::CapBrowserSourcesFps(30),
            });
        }

        // 9. Media files (checks actual optimization state so they flip to OPTIMIZADO!)
        let opt_db = crate::optimizer::load_optimized_media_set();
        let all_candidates: Vec<&MediaSourceInfo> = scene
            .media_sources
            .iter()
            .filter(|m| m.exists && (m.size_kb > 1500 || m.is_webm))
            .collect();
        let pending_media: Vec<&MediaSourceInfo> = all_candidates
            .iter()
            .copied()
            .filter(|m| !crate::optimizer::is_media_already_optimized(m, &opt_db))
            .collect();
        if !all_candidates.is_empty() {
            let total_mb: f64 =
                all_candidates.iter().map(|m| m.size_kb as f64).sum::<f64>() / 1024.0;
            let all_done = pending_media.is_empty();
            recs.push(Recommendation {
                id: "media_optimize_hint".into(),
                title: "Aligerar videos en bucle y overlays WebM".into(),
                description: if all_done {
                    "Todos los videos y overlays WebM detectados en la escena activa ya están optimizados."
                        .into()
                } else if report.hardware.ffmpeg_path.is_some() {
                    "Los videos a 60 fps o WebM VP8 con alfa consumen CPU continua. Se optimizarán a 30 fps con FFmpeg conservando el canal alfa y creando respaldo _original."
                        .into()
                } else {
                    "Los videos a 60 fps o WebM VP8 con alfa consumen CPU continua. No se detectó FFmpeg aún: usa el botón para instalarlo (winget) y optimizarlos a 30 fps."
                        .into()
                },
                category: RecCategory::Multimedia,
                severity: Severity::Opcional,
                current_value: if all_done {
                    format!("{}/{} optimizados ({:.1} MB)", all_candidates.len(), all_candidates.len(), total_mb)
                } else {
                    format!("{} pendiente(s) de {} ({:.1} MB)", pending_media.len(), all_candidates.len(), total_mb)
                },
                recommended_value: "30 fps / H.264 faststart o VP8 alfa ligero".into(),
                impact: "Reduce entre 50 % y 65 % el peso y decodificación".into(),
                requires_admin: false,
                already_applied: all_done,
                selected: false,
                action: RecAction::OptimizeHeavyMedia,
            });
        }
    }

    // 10. Extra Browser Docks manager
    if report.obs.extra_browser_docks.len() >= 4 {
        recs.push(Recommendation {
            id: "extra_docks_hint".into(),
            title: "Revisar paneles de navegador personalizados (Docks)".into(),
            description: format!(
                "Tienes {} docks de navegador activos ({}). Quita directamente aquí los que dupliquen una fuente ya existente en escena para ahorrar instancias Chromium.",
                report.obs.extra_browser_docks.len(),
                report.obs.extra_browser_docks.join(", ")
            ),
            category: RecCategory::ObsGlobal,
            severity: Severity::Opcional,
            current_value: format!("{} docks web activos", report.obs.extra_browser_docks.len()),
            recommended_value: "Eliminar solo duplicados".into(),
            impact: "~150–300 MB RAM por dock Chromium eliminado".into(),
            requires_admin: false,
            already_applied: false,
            selected: false,
            action: RecAction::ManageExtraBrowserDocks,
        });
    }

    // 11. Windows: Run OBS as Admin (D3D11 GPU priority)
    let run_admin_ok = report.windows.obs_run_as_admin;
    recs.push(Recommendation {
        id: "win_obs_runasadmin".into(),
        title: "Ejecutar OBS como Administrador (Prioridad GPU D3D11)".into(),
        description: if report.logs.d3d11_priority_failed {
            "Tu último log reportó 'D3D11 GPU priority setup failed (not admin?)'. Ejecutar obs64.exe como Admin garantiza prioridad de GPU en Direct3D 11."
                .into()
        } else {
            "Configura RUNASADMIN en HKCU\\...\\AppCompatFlags\\Layers para que Windows reserve prioridad de GPU D3D11 a OBS."
                .into()
        },
        category: RecCategory::Windows,
        severity: Severity::Critico,
        current_value: if run_admin_ok {
            "RUNASADMIN activo".into()
        } else {
            "No configurado".into()
        },
        recommended_value: "~ RUNASADMIN".into(),
        impact: "Evita stuttering y rendering lag cuando otras apps usan GPU".into(),
        requires_admin: false,
        already_applied: run_admin_ok,
        selected: !run_admin_ok,
        action: RecAction::EnableObsRunAsAdmin,
    });

    // 12. Windows: Disable Game DVR
    let gamedvr_off =
        report.windows.game_dvr_enabled == Some(false) && report.windows.app_capture_enabled != Some(true);
    recs.push(Recommendation {
        id: "win_gamedvr_off".into(),
        title: "Desactivar Windows Game DVR / AppCapture".into(),
        description: "Impide que Windows capture en segundo plano y reserve recursos del codificador de video por hardware (AMD AMF / NVENC / QSV).".into(),
        category: RecCategory::Windows,
        severity: Severity::Alto,
        current_value: match (report.windows.game_dvr_enabled, report.windows.app_capture_enabled) {
            (Some(false), Some(false)) => "Desactivado".into(),
            _ => "Activo o sin definir".into(),
        },
        recommended_value: "GameDVR=0, AppCapture=0".into(),
        impact: "Libera el encoder por hardware para stream y multistream".into(),
        requires_admin: false,
        already_applied: gamedvr_off,
        selected: !gamedvr_off,
        action: RecAction::DisableGameDvr,
    });

    // 13. Windows: MMCSS NetworkThrottlingIndex & SystemResponsiveness
    let mmcss_ok = report.windows.network_throttling_index == Some(0xFFFF_FFFF)
        && report.windows.system_responsiveness.unwrap_or(20) <= 10;
    recs.push(Recommendation {
        id: "win_mmcss".into(),
        title: "Optimizar red y respuesta multimedia de Windows (MMCSS)".into(),
        description: "Fija NetworkThrottlingIndex=0xFFFFFFFF y SystemResponsiveness=10 para evitar estrangulamiento de red en streams y multistream.".into(),
        category: RecCategory::Windows,
        severity: Severity::Alto,
        current_value: format!(
            "Throttle={}, Resp={}",
            report
                .windows
                .network_throttling_index
                .map(|v| format!("0x{:X}", v))
                .unwrap_or_else(|| "N/D".into()),
            report
                .windows
                .system_responsiveness
                .map(|v| v.to_string())
                .unwrap_or_else(|| "N/D".into())
        ),
        recommended_value: "Throttle=0xFFFFFFFF, Resp=10".into(),
        impact: "Menos paquetes perdidos en Twitch/Kick/TikTok/Restream".into(),
        requires_admin: true,
        already_applied: mmcss_ok,
        selected: !mmcss_ok,
        action: RecAction::OptimizeMmcssNetwork,
    });

    // 14. Windows: USB Selective Suspend OFF
    let usb_ok = report.windows.usb_selective_suspend_ac == Some(0);
    recs.push(Recommendation {
        id: "win_usb_suspend_off".into(),
        title: "Desactivar suspensión selectiva de USB".into(),
        description: "Evita microdesconexiones y buffering de audio en capturadoras USB, webcams e interfaces de audio durante directos largos.".into(),
        category: RecCategory::Windows,
        severity: Severity::Medio,
        current_value: match report.windows.usb_selective_suspend_ac {
            Some(0) => "Desactivada".into(),
            Some(1) => "Activada".into(),
            _ => "No verificado".into(),
        },
        recommended_value: "Desactivada (AC=0)".into(),
        impact: "Mayor estabilidad de capturadora, webcam y audio USB".into(),
        requires_admin: true,
        already_applied: usb_ok,
        selected: !usb_ok,
        action: RecAction::DisableUsbSelectiveSuspend,
    });

    // 15. Windows Defender Exclusions
    let def_ok = report.windows.defender_obs_excluded == Some(true);
    recs.push(Recommendation {
        id: "win_defender_excl".into(),
        title: "Excluir OBS de Windows Defender".into(),
        description: "Añade exclusiones para obs64.exe y %APPDATA%\\obs-studio para evitar escaneos en tiempo real durante el stream o grabación.".into(),
        category: RecCategory::Windows,
        severity: Severity::Medio,
        current_value: match report.windows.defender_obs_excluded {
            Some(true) => "obs64.exe excluido".into(),
            Some(false) => "No excluido".into(),
            None => "No verificado (requiere Admin)".into(),
        },
        recommended_value: "obs64.exe + obs-studio".into(),
        impact: "Reduce picos de CPU y lectura de disco en vivo".into(),
        requires_admin: true,
        already_applied: def_ok,
        selected: !def_ok,
        action: RecAction::AddDefenderExclusions,
    });

    // 16. Pagefile size check
    let pf_small = report
        .windows
        .pagefile_mb_min
        .map(|m| m < 2048)
        .unwrap_or(false);
    if pf_small || report.windows.pagefile_mb_min.is_some() {
        recs.push(Recommendation {
            id: "win_pagefile".into(),
            title: "Archivo de paginación suficiente para multistream".into(),
            description: "En equipos de 8–16 GB RAM, un pagefile fijo de 1 GB puede provocar cierres inesperados de OBS bajo carga. Se recomienda 4096–8192 MB.".into(),
            category: RecCategory::Windows,
            severity: Severity::Opcional,
            current_value: match (report.windows.pagefile_mb_min, report.windows.pagefile_mb_max) {
                (Some(mn), Some(mx)) => format!("{} MB – {} MB", mn, mx),
                _ => "Administrado por el sistema".into(),
            },
            recommended_value: "4096 MB – 8192 MB".into(),
            impact: "Previene crashes por falta de commit memory en directos".into(),
            requires_admin: true,
            already_applied: !pf_small,
            selected: pf_small,
            action: RecAction::ExpandPagefileRecommended,
        });
    }

    // Score calculation (weighted by severity, excluding ManualHint)
    let mut total_w = 0u32;
    let mut done_w = 0u32;
    for r in &recs {
        if matches!(
            r.action,
            RecAction::ManualHint
                | RecAction::OptimizeHeavyMedia
                | RecAction::ManageExtraBrowserDocks
        ) {
            continue;
        }
        let w = match r.severity {
            Severity::Critico => 20,
            Severity::Alto => 14,
            Severity::Medio => 9,
            Severity::Opcional => 5,
        };
        total_w += w;
        if r.already_applied {
            done_w += w;
        }
    }
    let score = if total_w > 0 {
        ((done_w as f32 / total_w as f32) * 100.0).round() as u32
    } else {
        100
    };

    (recs, score)
}

fn parse_first_number(s: &str) -> Option<u64> {
    let mut digits = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if !digits.is_empty() {
            break;
        }
    }
    digits.parse::<u64>().ok()
}

/// Estimates PC resource consumption (CPU, RAM, VRAM, GPU load, upload bandwidth)
/// from the currently scanned OBS configuration and hardware specs.
pub fn estimate_resource_usage(report: &ScanReport) -> ResourceEstimate {
    let threads = report.hardware.logical_cpus.max(2) as f32;
    let total_ram_mb = report.hardware.total_ram_mb.max(4096) as f32;
    let out = &report.obs.output_summary;
    let enc_lower = out.encoder.to_lowercase();
    let is_hw_enc = enc_lower.contains("amf")
        || enc_lower.contains("nvenc")
        || enc_lower.contains("qsv")
        || enc_lower.contains("texture")
        || enc_lower.contains("vt_h264");

    // Scale base CPU slightly by logical threads (reference: 12 threads)
    let cpu_scale = (12.0 / threads).clamp(0.45, 2.2);

    let mut breakdown = Vec::new();

    // 1. OBS Base + Horizontal Canvas + Main Encoder
    let base_is_1440 = out.base_res.contains("2560") || out.base_res.contains("1440");
    let base_is_720 = out.base_res.contains("1280") && out.base_res.contains("720");
    let fps_num = parse_first_number(&out.fps).unwrap_or(60) as f32;
    let fps_factor = (fps_num / 60.0).clamp(0.4, 1.5);

    let mut base_cpu = 4.5 * cpu_scale * fps_factor;
    let mut base_ram: u64 = 290;
    let mut base_vram: u64 = if base_is_1440 {
        260
    } else if base_is_720 {
        110
    } else {
        170
    };
    let mut gpu_pct = 9.0 * fps_factor;

    if is_hw_enc {
        base_cpu += 2.2 * cpu_scale;
        base_vram += 60;
        gpu_pct += 9.0;
    } else {
        base_cpu += 18.0 * cpu_scale * fps_factor;
        base_ram += 120;
    }

    breakdown.push(ResourceBreakdownItem {
        label: format!("OBS base + lienzo {} @ {}", out.base_res, out.fps),
        cpu_pct: base_cpu,
        ram_mb: base_ram,
        vram_mb: base_vram,
    });

    // 2. Aitum Vertical + Backtrack
    if out.vertical_enabled {
        let mut v_cpu = 2.5 * cpu_scale * fps_factor;
        let mut v_ram: u64 = 135;
        let mut v_vram: u64 = 85;
        gpu_pct += 7.5;
        if report.obs.vertical_backtrack_enabled == Some(true) {
            v_cpu += 4.0 * cpu_scale;
            v_ram += 95;
            v_vram += 80;
            gpu_pct += 10.0;
        }
        breakdown.push(ResourceBreakdownItem {
            label: if report.obs.vertical_backtrack_enabled == Some(true) {
                "Aitum Vertical + Backtrack (3.er encoder)".into()
            } else {
                "Aitum Vertical (lienzo + encoder)".into()
            },
            cpu_pct: v_cpu,
            ram_mb: v_ram,
            vram_mb: v_vram,
        });
    }

    // 3. Captures & Webcams (dshow_input)
    if let Some(sc) = &report.active_scene {
        if !sc.capture_sources.is_empty() {
            let mut c_cpu = 0.0_f32;
            let mut c_ram: u64 = 0;
            let mut c_vram: u64 = 0;
            for cap in &sc.capture_sources {
                let is_1080 = cap.resolution.contains("1920") || cap.resolution.contains("1080");
                let mult = if cap.deactivate_when_not_showing { 0.65 } else { 1.0 };
                c_cpu += (if is_1080 { 2.6 } else { 1.5 }) * cpu_scale * mult;
                c_ram += if is_1080 { 65 } else { 42 };
                c_vram += if is_1080 { 30 } else { 16 };
                gpu_pct += if is_1080 { 2.2 } else { 1.2 } * mult;
            }
            breakdown.push(ResourceBreakdownItem {
                label: format!("Capturas y webcams ({})", sc.capture_sources.len()),
                cpu_pct: c_cpu,
                ram_mb: c_ram,
                vram_mb: c_vram,
            });
        }

        // 4. Browser sources + Extra Docks (Chromium / CEF)
        let hw_accel = report.obs.browser_hw_accel.unwrap_or(true);
        let br_count = sc.browser_sources.len();
        let dock_count = report.obs.extra_browser_docks.len();
        if br_count > 0 || dock_count > 0 {
            let mut b_cpu = 0.0_f32;
            let mut b_ram: u64 = 0;
            let mut b_vram: u64 = 0;

            for br in &sc.browser_sources {
                let fps_m = if br.fps_custom && br.fps > 30 { 1.6 } else { 0.9 };
                let shut_m = if br.shutdown { 0.55 } else { 1.0 };
                b_cpu += 1.6 * cpu_scale * fps_m * shut_m;
                b_ram += (95.0 * shut_m) as u64;
                if hw_accel {
                    b_vram += 32;
                    gpu_pct += 1.8 * shut_m;
                }
            }

            if dock_count > 0 {
                b_cpu += (dock_count as f32) * 0.9 * cpu_scale;
                b_ram += (dock_count as u64) * 135;
                if hw_accel {
                    b_vram += (dock_count as u64) * 28;
                    gpu_pct += (dock_count as f32) * 1.1;
                }
            }

            breakdown.push(ResourceBreakdownItem {
                label: format!(
                    "Chromium: {} fuente(s) web + {} dock(s){}",
                    br_count,
                    dock_count,
                    if hw_accel { " (HW GPU)" } else { " (0% GPU)" }
                ),
                cpu_pct: b_cpu,
                ram_mb: b_ram,
                vram_mb: b_vram,
            });
        }

        // 5. Media sources (MP4 / WebM alpha)
        let active_media: Vec<&MediaSourceInfo> =
            sc.media_sources.iter().filter(|m| m.exists).collect();
        if !active_media.is_empty() {
            let mut m_cpu = 0.0_f32;
            let mut m_ram: u64 = 0;
            let mut m_vram: u64 = 0;
            for m in &active_media {
                let shut_m = if m.close_when_inactive { 0.55 } else { 1.0 };
                m_cpu += (if m.is_webm { 2.4 } else { 0.7 }) * cpu_scale * shut_m;
                m_ram += 26 + (m.size_kb / 512).min(45);
                if m.hw_decode {
                    m_vram += 14;
                }
            }
            breakdown.push(ResourceBreakdownItem {
                label: format!("Videos y overlays ({})", active_media.len()),
                cpu_pct: m_cpu,
                ram_mb: m_ram,
                vram_mb: m_vram,
            });
        }
    }

    // 6. Windows overhead (Game DVR active)
    if report.windows.game_dvr_enabled == Some(true)
        || report.windows.app_capture_enabled == Some(true)
    {
        gpu_pct += 5.0;
        breakdown.push(ResourceBreakdownItem {
            label: "Windows Game DVR activo".into(),
            cpu_pct: 2.5 * cpu_scale,
            ram_mb: 70,
            vram_mb: 45,
        });
    }

    let cpu_pct = breakdown
        .iter()
        .map(|b| b.cpu_pct)
        .sum::<f32>()
        .clamp(1.0, 100.0);
    let ram_mb: u64 = breakdown.iter().map(|b| b.ram_mb).sum();
    let vram_mb: u64 = breakdown.iter().map(|b| b.vram_mb).sum();
    let ram_pct_of_pc = ((ram_mb as f32 / total_ram_mb) * 100.0).clamp(1.0, 100.0);
    gpu_pct = gpu_pct.clamp(1.0, 100.0);

    // Upload bandwidth estimate (Mbps)
    let h_kbps = parse_first_number(&out.bitrate_kbps).unwrap_or(6000);
    let v_kbps = if out.vertical_enabled {
        parse_first_number(&out.vertical_bitrate).unwrap_or(4000)
    } else {
        0
    };
    let audio_kbps = if out.vertical_enabled { 320 } else { 160 };
    let upload_mbps = (h_kbps + v_kbps + audio_kbps) as f32 / 1000.0;

    let level_label = if cpu_pct >= 45.0 || ram_pct_of_pc >= 28.0 || gpu_pct >= 55.0 {
        "EXIGENTE".into()
    } else if cpu_pct >= 24.0 || ram_pct_of_pc >= 15.0 || gpu_pct >= 35.0 {
        "MODERADO".into()
    } else {
        "LIGERO".into()
    };

    ResourceEstimate {
        cpu_pct,
        ram_mb,
        ram_pct_of_pc,
        vram_mb,
        gpu_pct,
        upload_mbps,
        level_label,
        breakdown,
    }
}
