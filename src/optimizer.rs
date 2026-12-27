use crate::models::*;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn hidden_cmd(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub fn backups_root() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("OBSSOptimizer")
        .join("backups")
}

pub fn list_backups() -> Vec<BackupEntry> {
    let mut out = Vec::new();
    let root = backups_root();
    let Ok(entries) = fs::read_dir(root) else {
        return out;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("backup")
                .to_string();
            let count = fs::read_dir(&p).map(|rd| rd.count()).unwrap_or(0);
            out.push(BackupEntry {
                name,
                path: p,
                file_count: count,
            });
        }
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

pub fn create_backup(report: &ScanReport) -> Result<PathBuf, String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dir = backups_root().join(format!("backup_{}", ts));
    fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear carpeta de respaldo: {}", e))?;

    let mut targets: Vec<(&str, PathBuf)> = Vec::new();
    if let Some(p) = &report.obs.user_ini_path {
        targets.push(("user.ini", p.clone()));
    }
    if let Some(p) = &report.obs.global_ini_path {
        targets.push(("global.ini", p.clone()));
    }
    if let Some(p) = &report.obs.vertical_config_path {
        targets.push(("vertical_config.json", p.clone()));
    }
    if let Some(p) = &report.obs.modules_json_path {
        targets.push(("modules.json", p.clone()));
    }
    if let Some(sc) = &report.active_scene {
        let fname = sc
            .path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("scene.json");
        targets.push((fname, sc.path.clone()));
    }

    let mut manifest = Vec::new();
    for (label, src) in targets {
        if src.exists() {
            let dst = dir.join(label);
            fs::copy(&src, &dst)
                .map_err(|e| format!("Error respaldando {}: {}", src.display(), e))?;
            manifest.push(format!("{}={}", label, src.display()));
        }
    }
    fs::write(dir.join("manifest.txt"), manifest.join("\r\n"))
        .map_err(|e| format!("Error guardando manifest de respaldo: {}", e))?;
    Ok(dir)
}

pub fn restore_backup(entry: &BackupEntry) -> Result<String, String> {
    let manifest_path = entry.path.join("manifest.txt");
    let content = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("No se pudo leer manifest.txt: {}", e))?;
    let mut restored = 0usize;
    for line in content.lines() {
        if let Some((label, orig)) = line.split_once('=') {
            let src = entry.path.join(label.trim());
            let dst = PathBuf::from(orig.trim());
            if src.exists() {
                if let Some(parent) = dst.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                fs::copy(&src, &dst)
                    .map_err(|e| format!("Error restaurando {}: {}", dst.display(), e))?;
                restored += 1;
            }
        }
    }
    Ok(format!(
        "Se restauraron {} archivo(s) desde {}.",
        restored, entry.name
    ))
}

/// Updates or inserts a key inside a specific [Section] while preserving comments and other keys.
pub fn update_ini_key(path: &Path, section: &str, key: &str, value: &str) -> Result<(), String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("No se pudo leer {}: {}", path.display(), e))?;
    let newline = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    let target_header = format!("[{}]", section);
    let mut in_section = false;
    let mut section_found = false;
    let mut section_end_idx = lines.len();
    let mut key_updated = false;

    for (i, line) in lines.iter_mut().enumerate() {
        let trimmed = line.trim().trim_start_matches('\u{feff}');
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_section && !key_updated {
                section_end_idx = i;
                break;
            }
            in_section = trimmed.eq_ignore_ascii_case(&target_header);
            if in_section {
                section_found = true;
            }
            continue;
        }
        if in_section {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    *line = format!("{}={}", key, value);
                    key_updated = true;
                    break;
                }
            }
        }
    }

    if !key_updated {
        if section_found {
            lines.insert(section_end_idx, format!("{}={}", key, value));
        } else {
            if !lines.is_empty() && !lines.last().unwrap().is_empty() {
                lines.push(String::new());
            }
            lines.push(target_header);
            lines.push(format!("{}={}", key, value));
        }
    }

    let mut out = lines.join(newline);
    out.push_str(newline);
    fs::write(path, out).map_err(|e| format!("Error escribiendo {}: {}", path.display(), e))?;
    Ok(())
}

fn target_obs_ini(report: &ScanReport) -> Option<&Path> {
    report
        .obs
        .user_ini_path
        .as_deref()
        .or(report.obs.global_ini_path.as_deref())
}

pub fn optimized_media_db_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("OBSSOptimizer")
        .join("optimized_media.json")
}

pub fn load_optimized_media_set() -> Vec<String> {
    let p = optimized_media_db_path();
    let Ok(txt) = fs::read_to_string(p) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<String>>(&txt).unwrap_or_default()
}

pub fn mark_media_optimized(path: &Path) {
    let db = optimized_media_db_path();
    if let Some(parent) = db.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut list = load_optimized_media_set();
    let norm = path.to_string_lossy().replace('/', "\\").to_lowercase();
    if !list.iter().any(|x| x == &norm) {
        list.push(norm);
        if let Ok(out) = serde_json::to_string_pretty(&list) {
            let _ = fs::write(db, out);
        }
    }
}

pub fn is_media_already_optimized(m: &MediaSourceInfo, db: &[String]) -> bool {
    let norm = m.file_path.to_string_lossy().replace('/', "\\").to_lowercase();
    if db.iter().any(|x| x == &norm) {
        return true;
    }
    if norm.contains("_obssopt") {
        return true;
    }
    // Check if an _original backup file already sits next to it
    if let (Some(parent), Some(stem), Some(ext)) = (
        m.file_path.parent(),
        m.file_path.file_stem().and_then(|s| s.to_str()),
        m.file_path.extension().and_then(|s| s.to_str()),
    ) {
        if parent.join(format!("{}_original.{}", stem, ext)).exists() {
            return true;
        }
    }
    // Small non-WebM files (< 1500 KB) are already considered light
    !m.is_webm && m.size_kb <= 1500
}

pub fn set_vertical_backtrack(path: &Path, enabled: bool) -> Result<(), String> {
    let txt = fs::read_to_string(path)
        .map_err(|e| format!("No se pudo leer {}: {}", path.display(), e))?;
    let mut json: Value = serde_json::from_str(&txt)
        .map_err(|e| format!("JSON inválido en {}: {}", path.display(), e))?;
    if let Some(obj) = json.as_object_mut() {
        obj.insert("backtrack".into(), Value::Bool(enabled));
        if let Some(Value::Array(canvases)) = obj.get_mut("canvas") {
            for c in canvases {
                if let Some(co) = c.as_object_mut() {
                    co.insert("backtrack".into(), Value::Bool(enabled));
                }
            }
        }
    }
    let out = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
    fs::write(path, out).map_err(|e| format!("Error escribiendo {}: {}", path.display(), e))?;
    Ok(())
}

pub fn set_module_enabled(path: &Path, module_name: &str, enabled: bool) -> Result<(), String> {
    let txt = fs::read_to_string(path)
        .map_err(|e| format!("No se pudo leer {}: {}", path.display(), e))?;
    let mut json: Value = serde_json::from_str(&txt)
        .map_err(|e| format!("JSON inválido en {}: {}", path.display(), e))?;
    let mut found = false;
    if let Some(arr) = json.as_array_mut() {
        for item in arr {
            if item
                .get("module_name")
                .and_then(|v| v.as_str())
                .map(|s| s.eq_ignore_ascii_case(module_name))
                .unwrap_or(false)
            {
                if let Some(obj) = item.as_object_mut() {
                    obj.insert("enabled".into(), Value::Bool(enabled));
                    found = true;
                }
            }
        }
    }
    if found {
        let out = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
        fs::write(path, out).map_err(|e| format!("Error escribiendo {}: {}", path.display(), e))?;
    }
    Ok(())
}

pub fn patch_scene_sources<F>(scene_path: &Path, mut f: F) -> Result<usize, String>
where
    F: FnMut(&str, &mut serde_json::Map<String, Value>) -> bool,
{
    let txt = fs::read_to_string(scene_path)
        .map_err(|e| format!("No se pudo leer {}: {}", scene_path.display(), e))?;
    let mut json: Value = serde_json::from_str(&txt)
        .map_err(|e| format!("JSON inválido en {}: {}", scene_path.display(), e))?;
    let mut changed = 0usize;
    if let Some(sources) = json.get_mut("sources").and_then(|v| v.as_array_mut()) {
        for s in sources {
            let id = s
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if let Some(settings) = s.get_mut("settings").and_then(|v| v.as_object_mut()) {
                if f(&id, settings) {
                    changed += 1;
                }
            }
        }
    }
    if changed > 0 {
        let out = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
        fs::write(scene_path, out)
            .map_err(|e| format!("Error escribiendo {}: {}", scene_path.display(), e))?;
    }
    Ok(changed)
}

pub fn reg_add(key: &str, name: &str, reg_type: &str, data: &str) -> Result<(), String> {
    let out = hidden_cmd("reg")
        .args(["add", key, "/v", name, "/t", reg_type, "/d", data, "/f"])
        .output()
        .map_err(|e| format!("Error ejecutando reg.exe: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn apply_selected_recommendations(
    report: &ScanReport,
    selected_actions: &[RecAction],
) -> (Vec<String>, Vec<RecAction>) {
    let mut log = Vec::new();
    let mut pending_admin = Vec::new();

    // Backup before any file changes
    match create_backup(report) {
        Ok(dir) => log.push(format!("Respaldo creado en {}", dir.display())),
        Err(e) => {
            log.push(format!("ERROR respaldo: {}", e));
            return (log, pending_admin);
        }
    }

    for action in selected_actions {
        match action {
            RecAction::SetObsProcessPriorityHigh => {
                if let Some(ini) = target_obs_ini(report) {
                    match update_ini_key(ini, "General", "ProcessPriority", "High") {
                        Ok(_) => log.push("✓ ProcessPriority=High aplicado en OBS.".into()),
                        Err(e) => log.push(format!("✗ ProcessPriority: {}", e)),
                    }
                }
            }
            RecAction::DisableBrowserHwAccel => {
                if let Some(ini) = target_obs_ini(report) {
                    match update_ini_key(ini, "General", "BrowserHWAccel", "false") {
                        Ok(_) => log.push("✓ BrowserHWAccel=false aplicado en OBS.".into()),
                        Err(e) => log.push(format!("✗ BrowserHWAccel: {}", e)),
                    }
                }
            }
            RecAction::EnableSaveProjectors => {
                if let Some(ini) = target_obs_ini(report) {
                    match update_ini_key(ini, "General", "SaveProjectors", "true") {
                        Ok(_) => log.push("✓ SaveProjectors=true aplicado en OBS.".into()),
                        Err(e) => log.push(format!("✗ SaveProjectors: {}", e)),
                    }
                }
            }
            RecAction::DisableVerticalBacktrack => {
                if let Some(vp) = &report.obs.vertical_config_path {
                    match set_vertical_backtrack(vp, false) {
                        Ok(_) => log.push("✓ Backtrack de Aitum Vertical desactivado.".into()),
                        Err(e) => log.push(format!("✗ Backtrack: {}", e)),
                    }
                }
            }
            RecAction::DisableLegacyWinCaptureAudioModule => {
                if let Some(mp) = &report.obs.modules_json_path {
                    match set_module_enabled(mp, "win-capture-audio", false) {
                        Ok(_) => log.push("✓ Módulo heredado win-capture-audio deshabilitado.".into()),
                        Err(e) => log.push(format!("✗ win-capture-audio: {}", e)),
                    }
                }
            }
            RecAction::DeactivateCaptureDevicesWhenHidden => {
                if let Some(sc) = &report.active_scene {
                    let res = patch_scene_sources(&sc.path, |id, settings| {
                        if id == "dshow_input" {
                            let cur = settings
                                .get("deactivate_when_not_showing")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            if !cur {
                                settings.insert(
                                    "deactivate_when_not_showing".into(),
                                    Value::Bool(true),
                                );
                                return true;
                            }
                        }
                        false
                    });
                    match res {
                        Ok(n) => log.push(format!(
                            "✓ {} dispositivo(s) de captura configurados con deactivate_when_not_showing.",
                            n
                        )),
                        Err(e) => log.push(format!("✗ Capturas: {}", e)),
                    }
                }
            }
            RecAction::ShutdownBrowserSourcesWhenHidden => {
                if let Some(sc) = &report.active_scene {
                    let res = patch_scene_sources(&sc.path, |id, settings| {
                        if id == "browser_source" {
                            let cur = settings
                                .get("shutdown")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            if !cur {
                                settings.insert("shutdown".into(), Value::Bool(true));
                                return true;
                            }
                        }
                        false
                    });
                    match res {
                        Ok(n) => log.push(format!(
                            "✓ {} fuente(s) de navegador configuradas con shutdown al ocultarse.",
                            n
                        )),
                        Err(e) => log.push(format!("✗ Navegadores: {}", e)),
                    }
                }
            }
            RecAction::CapBrowserSourcesFps(cap) => {
                if let Some(sc) = &report.active_scene {
                    let res = patch_scene_sources(&sc.path, |id, settings| {
                        if id == "browser_source" {
                            let custom = settings
                                .get("fps_custom")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            let fps = settings.get("fps").and_then(|v| v.as_u64()).unwrap_or(30);
                            if custom && fps > *cap as u64 {
                                settings.insert("fps".into(), Value::Number((*cap as u64).into()));
                                return true;
                            }
                        }
                        false
                    });
                    match res {
                        Ok(n) => log.push(format!(
                            "✓ {} fuente(s) de navegador limitadas a {} fps.",
                            n, cap
                        )),
                        Err(e) => log.push(format!("✗ FPS Navegadores: {}", e)),
                    }
                }
            }
            RecAction::EnableObsRunAsAdmin => {
                if let Some(exe) = &report.obs.obs_exe_path {
                    let exe_str = exe.to_string_lossy();
                    match reg_add(
                        r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers",
                        &exe_str,
                        "REG_SZ",
                        "~ RUNASADMIN",
                    ) {
                        Ok(_) => log.push("✓ obs64.exe configurado con RUNASADMIN (D3D11 GPU priority).".into()),
                        Err(e) => log.push(format!("✗ RUNASADMIN: {}", e)),
                    }
                }
            }
            RecAction::DisableGameDvr => {
                let r1 = reg_add(r"HKCU\System\GameConfigStore", "GameDVR_Enabled", "REG_DWORD", "0");
                let r2 = reg_add(
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR",
                    "AppCaptureEnabled",
                    "REG_DWORD",
                    "0",
                );
                if r1.is_ok() && r2.is_ok() {
                    log.push("✓ Windows Game DVR y AppCapture desactivados.".into());
                } else {
                    log.push("✗ No se pudo desactivar Game DVR por completo.".into());
                }
            }
            // Admin-only actions
            RecAction::RemoveDuplicatePluginFiles
            | RecAction::OptimizeMmcssNetwork
            | RecAction::DisableUsbSelectiveSuspend
            | RecAction::AddDefenderExclusions
            | RecAction::ExpandPagefileRecommended => {
                if report.hardware.is_admin {
                    match apply_single_admin_action(report, action) {
                        Ok(msg) => log.push(format!("✓ {}", msg)),
                        Err(e) => log.push(format!("✗ {}", e)),
                    }
                } else {
                    pending_admin.push(action.clone());
                }
            }
            RecAction::OptimizeHeavyMedia => {
                let msgs = optimize_all_heavy_media(report, 30);
                log.extend(msgs);
            }
            RecAction::ManageExtraBrowserDocks | RecAction::ManualHint => {}
        }
    }

    if !pending_admin.is_empty() {
        log.push(format!(
            "ℹ {} ajuste(s) requieren permisos de Administrador. Usa 'Ejecutar / Exportar script Admin'.",
            pending_admin.len()
        ));
    }
    (log, pending_admin)
}

fn apply_single_admin_action(report: &ScanReport, action: &RecAction) -> Result<String, String> {
    match action {
        RecAction::RemoveDuplicatePluginFiles => {
            let mut removed = 0usize;
            for f in report
                .plugins
                .duplicate_files
                .iter()
                .chain(report.plugins.stale_old_files.iter())
            {
                if f.exists() && fs::remove_file(f).is_ok() {
                    removed += 1;
                }
            }
            Ok(format!("{} archivo(s) duplicados/.old eliminados.", removed))
        }
        RecAction::OptimizeMmcssNetwork => {
            reg_add(
                r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
                "NetworkThrottlingIndex",
                "REG_DWORD",
                "4294967295",
            )?;
            reg_add(
                r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
                "SystemResponsiveness",
                "REG_DWORD",
                "10",
            )?;
            Ok("MMCSS optimizado (NetworkThrottlingIndex=0xFFFFFFFF, SystemResponsiveness=10).".into())
        }
        RecAction::DisableUsbSelectiveSuspend => {
            let _ = hidden_cmd("powercfg")
                .args([
                    "/SETACVALUEINDEX",
                    "SCHEME_CURRENT",
                    "2a737441-1930-4402-8d77-b2bebba308a3",
                    "48e6b7a6-50f5-4782-a5d4-53bb8f07e226",
                    "0",
                ])
                .output();
            let _ = hidden_cmd("powercfg").args(["/SETACTIVE", "SCHEME_CURRENT"]).output();
            Ok("Suspensión selectiva de USB desactivada en plan actual.".into())
        }
        RecAction::AddDefenderExclusions => {
            let obs_dir = report.obs.obs_dir.to_string_lossy().replace('\'', "''");
            let obs_exe = report
                .obs
                .obs_exe_path
                .as_ref()
                .map(|p| p.to_string_lossy().replace('\'', "''"))
                .unwrap_or_default();
            let mut cmd = format!(
                "Add-MpPreference -ExclusionProcess 'obs64.exe' -ErrorAction SilentlyContinue; Add-MpPreference -ExclusionPath '{}' -ErrorAction SilentlyContinue",
                obs_dir
            );
            if !obs_exe.is_empty() {
                cmd.push_str(&format!(
                    "; Add-MpPreference -ExclusionProcess '{}' -ErrorAction SilentlyContinue",
                    obs_exe
                ));
            }
            let _ = hidden_cmd("powershell")
                .args(["-NoProfile", "-Command", &cmd])
                .output();
            let receipt_dir = dirs::config_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("OBSSOptimizer");
            let _ = fs::create_dir_all(&receipt_dir);
            let _ = fs::write(
                receipt_dir.join("admin_status.json"),
                "{\"defender_obs_excluded\":true}",
            );
            Ok("Exclusiones de Windows Defender agregadas para OBS.".into())
        }
        RecAction::ExpandPagefileRecommended => {
            let _ = reg_add(
                r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management",
                "PagingFiles",
                "REG_MULTI_SZ",
                "C:\\pagefile.sys 4096 8192",
            )?;
            Ok("Pagefile configurado a 4096–8192 MB (aplica tras reiniciar).".into())
        }
        _ => Ok("Sin cambios.".into()),
    }
}

pub fn export_admin_script(report: &ScanReport, actions: &[RecAction]) -> Result<PathBuf, String> {
    let dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("OBSSOptimizer");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let script_path = dir.join("obss_admin_tweaks.ps1");

    let mut lines = vec![
        "# OBSSOptimizer - Script de ajustes que requieren Administrador".to_string(),
        "# Solo modifica ajustes de OBS y de Windows que afectan a OBS.".to_string(),
        "$ErrorActionPreference = 'Continue'".to_string(),
        "$receiptDir = Join-Path $env:APPDATA 'OBSSOptimizer'".to_string(),
        "New-Item -ItemType Directory -Force -Path $receiptDir | Out-Null".to_string(),
        "$receiptPath = Join-Path $receiptDir 'admin_status.json'".to_string(),
        String::new(),
    ];

    for a in actions {
        match a {
            RecAction::RemoveDuplicatePluginFiles => {
                lines.push("# Limpiar plugins duplicados y .old".into());
                for f in report
                    .plugins
                    .duplicate_files
                    .iter()
                    .chain(report.plugins.stale_old_files.iter())
                {
                    lines.push(format!(
                        "Remove-Item -LiteralPath '{}' -Force -ErrorAction SilentlyContinue",
                        f.to_string_lossy().replace('\'', "''")
                    ));
                }
                lines.push(String::new());
            }
            RecAction::OptimizeMmcssNetwork => {
                lines.push("# Optimizar MMCSS (red y multimedia)".into());
                lines.push("reg add \"HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile\" /v NetworkThrottlingIndex /t REG_DWORD /d 4294967295 /f".into());
                lines.push("reg add \"HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile\" /v SystemResponsiveness /t REG_DWORD /d 10 /f".into());
                lines.push(String::new());
            }
            RecAction::DisableUsbSelectiveSuspend => {
                lines.push("# Desactivar suspensión selectiva de USB".into());
                lines.push("powercfg /SETACVALUEINDEX SCHEME_CURRENT 2a737441-1930-4402-8d77-b2bebba308a3 48e6b7a6-50f5-4782-a5d4-53bb8f07e226 0".into());
                lines.push("powercfg /SETACTIVE SCHEME_CURRENT".into());
                lines.push(String::new());
            }
            RecAction::AddDefenderExclusions => {
                lines.push("# Exclusiones de Windows Defender para OBS".into());
                lines.push("try {".into());
                lines.push("  Add-MpPreference -ExclusionProcess 'obs64.exe' -ErrorAction Stop".into());
                if let Some(exe) = &report.obs.obs_exe_path {
                    lines.push(format!(
                        "  Add-MpPreference -ExclusionProcess '{}' -ErrorAction SilentlyContinue",
                        exe.to_string_lossy().replace('\'', "''")
                    ));
                }
                lines.push(format!(
                    "  Add-MpPreference -ExclusionPath '{}' -ErrorAction SilentlyContinue",
                    report.obs.obs_dir.to_string_lossy().replace('\'', "''")
                ));
                lines.push("  $mp = Get-MpPreference -ErrorAction SilentlyContinue".into());
                lines.push("  $ok = (($mp.ExclusionProcess -join ';').ToLower() -like '*obs64.exe*')".into());
                lines.push("  if ($ok) {".into());
                lines.push("    Write-Host '[OK] Exclusion de obs64.exe verificada en Windows Defender.' -ForegroundColor Green".into());
                lines.push("    '{\"defender_obs_excluded\":true}' | Set-Content -Path $receiptPath -Encoding ASCII".into());
                lines.push("  } else {".into());
                lines.push("    Write-Host '[AVISO] Windows Defender no confirmo la exclusion (revisa Proteccion contra alteraciones).' -ForegroundColor Yellow".into());
                lines.push("  }".into());
                lines.push("} catch {".into());
                lines.push("  Write-Host ('[ERROR] ' + $_.Exception.Message) -ForegroundColor Red".into());
                lines.push("}".into());
                lines.push(String::new());
            }
            RecAction::ExpandPagefileRecommended => {
                lines.push("# Ampliar archivo de paginación (4-8 GB, aplica tras reiniciar)".into());
                lines.push("reg add \"HKLM\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management\" /v PagingFiles /t REG_MULTI_SZ /d \"C:\\pagefile.sys 4096 8192\" /f".into());
                lines.push(String::new());
            }
            _ => {}
        }
    }

    lines.push("Write-Host 'Listo: ajustes de OBSSOptimizer aplicados.' -ForegroundColor Green".into());
    lines.push("Pause".into());

    fs::write(&script_path, lines.join("\r\n"))
        .map_err(|e| format!("Error guardando script: {}", e))?;
    Ok(script_path)
}

pub fn run_script_elevated(script_path: &Path) -> Result<(), String> {
    let sp = script_path.to_string_lossy().replace('\'', "''");
    let ps_cmd = format!(
        "Start-Process -FilePath powershell.exe -Verb RunAs -Wait -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','\"{sp}\"'"
    );
    let out = hidden_cmd("powershell")
        .args(["-NoProfile", "-Command", &ps_cmd])
        .output()
        .map_err(|e| format!("Error lanzando elevación UAC: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if stderr.is_empty() {
            Err("Elevación UAC cancelada por el usuario.".into())
        } else {
            Err(stderr)
        }
    }
}

pub fn remove_extra_browser_dock(report: &ScanReport, title_to_remove: &str) -> Result<String, String> {
    let _ = create_backup(report)?;
    let ini = target_obs_ini(report)
        .ok_or_else(|| "No se encontró user.ini ni global.ini de OBS.".to_string())?;
    let parsed = crate::scanner::parse_ini(ini);
    let raw = parsed
        .get("BasicWindow")
        .and_then(|m| m.get("ExtraBrowserDocks"))
        .ok_or_else(|| "No se encontró ExtraBrowserDocks en la configuración.".to_string())?;
    let unescaped = raw.replace("\\\"", "\"").replace("\\\\", "\\");
    let mut arr: Vec<Value> = serde_json::from_str(&unescaped)
        .map_err(|e| format!("No se pudo leer ExtraBrowserDocks: {}", e))?;
    let before = arr.len();
    arr.retain(|item| {
        item.get("title")
            .and_then(|t| t.as_str())
            .map(|t| !t.eq_ignore_ascii_case(title_to_remove))
            .unwrap_or(true)
    });
    if arr.len() == before {
        return Err(format!("No se encontró el dock '{}'.", title_to_remove));
    }
    let compact = serde_json::to_string(&arr).map_err(|e| e.to_string())?;
    let escaped = compact.replace('\\', "\\\\").replace('"', "\\\"");
    update_ini_key(ini, "BasicWindow", "ExtraBrowserDocks", &escaped)?;
    Ok(format!(
        "✓ Dock '{}' eliminado (quedan {}).",
        title_to_remove,
        arr.len()
    ))
}

pub fn optimize_all_heavy_media(report: &ScanReport, target_fps: u32) -> Vec<String> {
    let mut msgs = Vec::new();
    let Some(ffmpeg) = &report.hardware.ffmpeg_path else {
        msgs.push("✗ No se encontró FFmpeg en el equipo. Usa 'Instalar FFmpeg (winget)' para habilitar la compresión.".into());
        return msgs;
    };
    let Some(sc) = &report.active_scene else {
        msgs.push("✗ No hay escena activa analizada.".into());
        return msgs;
    };
    let heavy: Vec<&MediaSourceInfo> = sc
        .media_sources
        .iter()
        .filter(|m| m.exists && (m.size_kb > 1500 || m.is_webm))
        .collect();
    if heavy.is_empty() {
        msgs.push("ℹ No se encontraron videos pesados o WebM en la escena activa.".into());
        return msgs;
    }
    for m in heavy {
        match optimize_media_file_ffmpeg(ffmpeg, &m.file_path, target_fps) {
            Ok(msg) => msgs.push(format!("{} — {}", m.name, msg)),
            Err(e) => msgs.push(format!("✗ {} — {}", m.name, e)),
        }
    }
    msgs
}

pub fn install_ffmpeg_winget() -> Result<(), String> {
    let out = hidden_cmd("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Start-Process powershell.exe -ArgumentList '-NoExit -Command \"winget install --id Gyan.FFmpeg -e --accept-source-agreements --accept-package-agreements\"'",
        ])
        .output()
        .map_err(|e| format!("No se pudo lanzar winget: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn apply_manual_obs_tuning(report: &ScanReport, tuning: &TuningSettings) -> Vec<String> {
    let mut log = Vec::new();
    if let Err(e) = create_backup(report) {
        log.push(format!("✗ Respaldo falló: {}", e));
        return log;
    }
    if let Some(ini) = target_obs_ini(report) {
        if update_ini_key(ini, "General", "ProcessPriority", &tuning.process_priority).is_ok() {
            log.push(format!("✓ ProcessPriority={} guardado.", tuning.process_priority));
        }
        if update_ini_key(
            ini,
            "General",
            "BrowserHWAccel",
            if tuning.browser_hw_accel { "true" } else { "false" },
        )
        .is_ok()
        {
            log.push(format!("✓ BrowserHWAccel={} guardado.", tuning.browser_hw_accel));
        }
        if update_ini_key(
            ini,
            "General",
            "SaveProjectors",
            if tuning.save_projectors { "true" } else { "false" },
        )
        .is_ok()
        {
            log.push(format!("✓ SaveProjectors={} guardado.", tuning.save_projectors));
        }
    }
    if let Some(vp) = &report.obs.vertical_config_path {
        if set_vertical_backtrack(vp, tuning.vertical_backtrack).is_ok() {
            log.push(format!(
                "✓ Aitum Vertical Backtrack={} guardado.",
                tuning.vertical_backtrack
            ));
        }
    }
    log
}

pub fn optimize_media_file_ffmpeg(ffmpeg: &Path, input: &Path, target_fps: u32) -> Result<String, String> {
    let is_webm = input
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("webm"))
        .unwrap_or(false);
    let orig_bytes = fs::metadata(input).map(|m| m.len()).unwrap_or(0);
    let parent = input.parent().unwrap_or_else(|| Path::new("."));
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("media");
    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let tmp_out = parent.join(format!("{}_obss_tmp.{}", stem, ext));
    let backup = parent.join(format!("{}_original.{}", stem, ext));

    let mut cmd = hidden_cmd(ffmpeg.to_string_lossy().as_ref());
    cmd.args(["-y"]);
    if is_webm {
        // Use libvpx decoder BEFORE -i so WebM alpha channel side data is preserved
        cmd.args(["-c:v", "libvpx"]);
    }
    cmd.arg("-i").arg(input);
    if is_webm {
        cmd.args([
            "-r",
            &target_fps.to_string(),
            "-c:v",
            "libvpx",
            "-pix_fmt",
            "yuva420p",
            "-auto-alt-ref",
            "0",
            "-crf",
            "24",
            "-b:v",
            "1200k",
            "-metadata:s:v:0",
            "alpha_mode=1",
            "-an",
        ]);
    } else {
        cmd.args([
            "-r",
            &target_fps.to_string(),
            "-c:v",
            "libx264",
            "-profile:v",
            "main",
            "-crf",
            "23",
            "-preset",
            "fast",
            "-movflags",
            "+faststart",
        ]);
    }
    cmd.arg(&tmp_out);

    let out = cmd
        .output()
        .map_err(|e| format!("No se pudo ejecutar FFmpeg: {}", e))?;
    if !out.status.success() {
        let _ = fs::remove_file(&tmp_out);
        let err_tail = String::from_utf8_lossy(&out.stderr)
            .lines()
            .rev()
            .find(|l| l.contains("Error") || l.contains("does not work") || l.contains("Invalid") || l.contains("failed"))
            .unwrap_or("error desconocido")
            .trim()
            .to_string();
        return Err(format!("FFmpeg falló: {}", err_tail));
    }
    let new_bytes = fs::metadata(&tmp_out).map(|m| m.len()).unwrap_or(orig_bytes);
    if new_bytes >= orig_bytes {
        let _ = fs::remove_file(&tmp_out);
        mark_media_optimized(input);
        return Ok("✓ Ya estaba optimizado (marcado como listo).".into());
    }
    if !backup.exists() {
        fs::copy(input, &backup).map_err(|e| format!("Error respaldando original: {}", e))?;
    }
    fs::rename(&tmp_out, input).map_err(|e| format!("Error reemplazando archivo: {}", e))?;
    mark_media_optimized(input);
    let pct = 100.0 * (1.0 - (new_bytes as f64 / orig_bytes.max(1) as f64));
    Ok(format!(
        "✓ Optimizado: {} KB → {} KB (-{:.1}%)",
        orig_bytes / 1024,
        new_bytes / 1024,
        pct
    ))
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect::<String>()
        .trim()
        .to_string()
}

fn optimize_video_with_options(
    ffmpeg: &Path,
    input: &Path,
    output: &Path,
    target_fps: u32,
    max_res: MaxResPreset,
    crf: u32,
) -> Result<(u64, u64), String> {
    let is_webm = input
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("webm"))
        .unwrap_or(false);
    let orig_bytes = fs::metadata(input).map(|m| m.len()).unwrap_or(0);

    let mut cmd = hidden_cmd(ffmpeg.to_string_lossy().as_ref());
    cmd.args(["-y"]);
    if is_webm {
        // Use libvpx decoder BEFORE -i so WebM alpha channel side data is preserved
        cmd.args(["-c:v", "libvpx"]);
    }
    cmd.arg("-i").arg(input);

    if let Some((mw, mh)) = max_res.dims() {
        let vf = format!(
            "scale='min({},iw)':'min({},ih)':force_original_aspect_ratio=decrease:force_divisible_by=2",
            mw, mh
        );
        cmd.args(["-vf", &vf]);
    }

    if is_webm {
        let webm_crf = crf.clamp(20, 40);
        cmd.args([
            "-r",
            &target_fps.to_string(),
            "-c:v",
            "libvpx",
            "-pix_fmt",
            "yuva420p",
            "-auto-alt-ref",
            "0",
            "-crf",
            &webm_crf.to_string(),
            "-b:v",
            "1000k",
            "-metadata:s:v:0",
            "alpha_mode=1",
            "-an",
        ]);
    } else {
        let h264_crf = crf.clamp(18, 35);
        cmd.args([
            "-r",
            &target_fps.to_string(),
            "-c:v",
            "libx264",
            "-profile:v",
            "main",
            "-crf",
            &h264_crf.to_string(),
            "-preset",
            "fast",
            "-movflags",
            "+faststart",
        ]);
    }
    cmd.arg(output);

    let out = cmd
        .output()
        .map_err(|e| format!("No se pudo ejecutar FFmpeg: {}", e))?;
    if !out.status.success() {
        let _ = fs::remove_file(output);
        let err_tail = String::from_utf8_lossy(&out.stderr)
            .lines()
            .rev()
            .find(|l| l.contains("Error") || l.contains("does not work") || l.contains("Invalid") || l.contains("failed"))
            .unwrap_or("error desconocido")
            .trim()
            .to_string();
        return Err(format!("FFmpeg falló: {}", err_tail));
    }
    let new_bytes = fs::metadata(output).map(|m| m.len()).unwrap_or(orig_bytes);
    Ok((orig_bytes, new_bytes))
}

fn optimize_image_powershell(
    input: &Path,
    output: &Path,
    max_width: u32,
) -> Result<(u64, u64), String> {
    let orig_bytes = fs::metadata(input).map(|m| m.len()).unwrap_or(0);
    let in_s = input.to_string_lossy().replace('\'', "''");
    let out_s = output.to_string_lossy().replace('\'', "''");
    let ps = format!(
        r#"Add-Type -AssemblyName System.Drawing
$img = [System.Drawing.Image]::FromFile('{in_s}')
$w = $img.Width; $h = $img.Height
if ($w -gt {max_width}) {{
  $nh = [int][Math]::Round($h * ({max_width}.0 / $w))
  $nw = {max_width}
}} else {{
  $nw = $w; $nh = $h
}}
$bmp = New-Object System.Drawing.Bitmap($nw, $nh, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$g.DrawImage($img, 0, 0, $nw, $nh)
$g.Dispose()
$img.Dispose()
$ext = [System.IO.Path]::GetExtension('{out_s}').ToLower()
if ($ext -eq '.jpg' -or $ext -eq '.jpeg') {{
  $enc = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object {{ $_.MimeType -eq 'image/jpeg' }}
  $ep = New-Object System.Drawing.Imaging.EncoderParameters(1)
  $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter([System.Drawing.Imaging.Encoder]::Quality, [long]82)
  $bmp.Save('{out_s}', $enc, $ep)
}} else {{
  $bmp.Save('{out_s}', [System.Drawing.Imaging.ImageFormat]::Png)
}}
$bmp.Dispose()"#
    );
    let out = hidden_cmd("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
        .output()
        .map_err(|e| format!("Error ejecutando PowerShell para imagen: {}", e))?;
    if !out.status.success() {
        let _ = fs::remove_file(output);
        return Err("No se pudo optimizar la imagen.".into());
    }
    let new_bytes = fs::metadata(output).map(|m| m.len()).unwrap_or(orig_bytes);
    Ok((orig_bytes, new_bytes))
}

/// Optimizes one or more scene collections, either overwriting in place (with backup)
/// or writing a new collection named `<name><suffix>`.
pub fn optimize_scene_collections(
    report: &ScanReport,
    opts: &SceneOptOptions,
) -> Vec<String> {
    let mut logs = Vec::new();
    let targets: Vec<&SceneCollectionInfo> = if opts.optimize_all_collections {
        report.scenes.iter().collect()
    } else if let Some(sc) = report.scenes.get(opts.selected_collection_idx) {
        vec![sc]
    } else if let Some(sc) = &report.active_scene {
        vec![sc]
    } else {
        return vec!["✗ No se encontró ninguna colección de escenas para optimizar.".into()];
    };

    if opts.target_mode == SceneOptTarget::OverwriteCurrent {
        match create_backup(report) {
            Ok(d) => logs.push(format!("Respaldo creado en {}", d.display())),
            Err(e) => {
                logs.push(format!("✗ No se pudo respaldar antes de sobreescribir: {}", e));
                return logs;
            }
        }
    }

    let suffix = if opts.copy_suffix.trim().is_empty() {
        " (OBSSOptimizer)".to_string()
    } else {
        opts.copy_suffix.clone()
    };

    for sc in targets {
        let raw = match fs::read_to_string(&sc.path) {
            Ok(t) => t,
            Err(e) => {
                logs.push(format!("✗ No se pudo leer {}: {}", sc.name, e));
                continue;
            }
        };
        let mut json: Value = match serde_json::from_str(&raw) {
            Ok(j) => j,
            Err(e) => {
                logs.push(format!("✗ JSON inválido en {}: {}", sc.name, e));
                continue;
            }
        };

        let is_copy = opts.target_mode == SceneOptTarget::CreateNewCopy;
        let out_name = if is_copy {
            let base = sc
                .name
                .strip_suffix(&suffix)
                .unwrap_or(&sc.name)
                .trim_end();
            format!("{}{}", base, suffix)
        } else {
            sc.name.clone()
        };

        let out_path = if is_copy {
            let parent = sc.path.parent().unwrap_or_else(|| Path::new("."));
            parent.join(format!("{}.json", sanitize_filename(&out_name)))
        } else {
            sc.path.clone()
        };

        if let Some(obj) = json.as_object_mut() {
            obj.insert("name".into(), Value::String(out_name.clone()));
        }

        let mut cap_changed = 0usize;
        let mut br_changed = 0usize;
        let mut media_changed = 0usize;
        let mut img_changed = 0usize;
        let mut bytes_saved: i64 = 0;

        if let Some(sources) = json.get_mut("sources").and_then(|v| v.as_array_mut()) {
            for s in sources {
                let id = s
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let sname = s
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string();
                let Some(settings) = s.get_mut("settings").and_then(|v| v.as_object_mut()) else {
                    continue;
                };

                match id.as_str() {
                    "dshow_input" => {
                        let mut touched = false;
                        if opts.deactivate_captures {
                            let cur = settings
                                .get("deactivate_when_not_showing")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            if !cur {
                                settings.insert("deactivate_when_not_showing".into(), Value::Bool(true));
                                touched = true;
                            }
                        }
                        if let Some((mw, mh)) = opts.capture_res_preset.dims() {
                            let res_str = format!("{}x{}", mw, mh);
                            if settings.get("resolution").and_then(|v| v.as_str()) != Some(&res_str) {
                                settings.insert("resolution".into(), Value::String(res_str));
                                settings.insert("res_type".into(), Value::Number(1.into()));
                                touched = true;
                            }
                        }
                        if touched {
                            cap_changed += 1;
                        }
                    }
                    "browser_source" => {
                        let mut touched = false;
                        if opts.shutdown_browsers {
                            let cur = settings
                                .get("shutdown")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            if !cur {
                                settings.insert("shutdown".into(), Value::Bool(true));
                                touched = true;
                            }
                        }
                        if opts.cap_browser_fps {
                            let cur_fps = settings.get("fps").and_then(|v| v.as_u64()).unwrap_or(30);
                            let cur_custom = settings
                                .get("fps_custom")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            if !cur_custom || cur_fps > opts.browser_fps_cap as u64 {
                                settings.insert("fps_custom".into(), Value::Bool(true));
                                settings.insert(
                                    "fps".into(),
                                    Value::Number((opts.browser_fps_cap as u64).into()),
                                );
                                touched = true;
                            }
                        }
                        if let Some((mw, mh)) = opts.browser_res_preset.dims() {
                            let w = settings.get("width").and_then(|v| v.as_u64()).unwrap_or(800);
                            let h = settings.get("height").and_then(|v| v.as_u64()).unwrap_or(600);
                            if w > mw || h > mh {
                                let ratio = (mw as f64 / w as f64).min(mh as f64 / h as f64);
                                let nw = ((w as f64 * ratio).round() as u64).max(16);
                                let nh = ((h as f64 * ratio).round() as u64).max(16);
                                settings.insert("width".into(), Value::Number(nw.into()));
                                settings.insert("height".into(), Value::Number(nh.into()));
                                touched = true;
                            }
                        }
                        if touched {
                            br_changed += 1;
                        }
                    }
                    "ffmpeg_source" => {
                        if opts.close_inactive_media {
                            let cur = settings
                                .get("close_when_inactive")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            if !cur {
                                settings.insert("close_when_inactive".into(), Value::Bool(true));
                                media_changed += 1;
                            }
                        }
                        if opts.recompress_videos_ffmpeg {
                            if let Some(ffmpeg) = &report.hardware.ffmpeg_path {
                                if let Some(fp_str) = settings.get("local_file").and_then(|v| v.as_str()) {
                                    let fp = PathBuf::from(fp_str);
                                    if fp.exists() {
                                        let parent = fp.parent().unwrap_or_else(|| Path::new("."));
                                        let stem = fp.file_stem().and_then(|x| x.to_str()).unwrap_or("video");
                                        let ext = fp.extension().and_then(|x| x.to_str()).unwrap_or("mp4");
                                        let target_fp = if is_copy {
                                            parent.join(format!("{}_obssopt.{}", stem, ext))
                                        } else {
                                            parent.join(format!("{}_obssopt_tmp.{}", stem, ext))
                                        };
                                        match optimize_video_with_options(
                                            ffmpeg,
                                            &fp,
                                            &target_fp,
                                            opts.video_target_fps,
                                            opts.video_max_res,
                                            opts.video_crf,
                                        ) {
                                            Ok((orig_b, new_b)) if new_b < orig_b => {
                                                bytes_saved += (orig_b - new_b) as i64;
                                                if is_copy {
                                                    settings.insert(
                                                        "local_file".into(),
                                                        Value::String(target_fp.to_string_lossy().to_string()),
                                                    );
                                                    mark_media_optimized(&target_fp);
                                                } else {
                                                    let bkp = parent.join(format!("{}_original.{}", stem, ext));
                                                    if !bkp.exists() {
                                                        let _ = fs::copy(&fp, &bkp);
                                                    }
                                                    let _ = fs::rename(&target_fp, &fp);
                                                    mark_media_optimized(&fp);
                                                }
                                                media_changed += 1;
                                                logs.push(format!(
                                                    "✓ Video '{}': {} KB → {} KB",
                                                    sname,
                                                    orig_b / 1024,
                                                    new_b / 1024
                                                ));
                                            }
                                            Ok(_) => {
                                                let _ = fs::remove_file(&target_fp);
                                                mark_media_optimized(&fp);
                                            }
                                            Err(e) => {
                                                logs.push(format!("✗ Video '{}': {}", sname, e));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    "image_source" => {
                        if opts.recompress_images {
                            if let Some(fp_str) = settings.get("file").and_then(|v| v.as_str()) {
                                let fp = PathBuf::from(fp_str);
                                let ext = fp
                                    .extension()
                                    .and_then(|e| e.to_str())
                                    .unwrap_or("")
                                    .to_lowercase();
                                if fp.exists() && matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp") {
                                    let size_kb = fs::metadata(&fp).map(|m| m.len() / 1024).unwrap_or(0);
                                    if size_kb >= opts.image_min_kb {
                                        let parent = fp.parent().unwrap_or_else(|| Path::new("."));
                                        let stem = fp.file_stem().and_then(|x| x.to_str()).unwrap_or("img");
                                        let out_ext = if ext == "bmp" { "png" } else { ext.as_str() };
                                        let target_fp = if is_copy {
                                            parent.join(format!("{}_obssopt.{}", stem, out_ext))
                                        } else {
                                            parent.join(format!("{}_obssopt_tmp.{}", stem, out_ext))
                                        };
                                        match optimize_image_powershell(&fp, &target_fp, opts.image_max_width) {
                                            Ok((orig_b, new_b)) if new_b < orig_b => {
                                                bytes_saved += (orig_b - new_b) as i64;
                                                if is_copy {
                                                    settings.insert(
                                                        "file".into(),
                                                        Value::String(target_fp.to_string_lossy().to_string()),
                                                    );
                                                } else {
                                                    let bkp = parent.join(format!("{}_original.{}", stem, ext));
                                                    if !bkp.exists() {
                                                        let _ = fs::copy(&fp, &bkp);
                                                    }
                                                    let final_fp = parent.join(format!("{}.{}", stem, out_ext));
                                                    let _ = fs::rename(&target_fp, &final_fp);
                                                    if out_ext != ext {
                                                        settings.insert(
                                                            "file".into(),
                                                            Value::String(final_fp.to_string_lossy().to_string()),
                                                        );
                                                    }
                                                }
                                                img_changed += 1;
                                                logs.push(format!(
                                                    "✓ Imagen '{}': {} KB → {} KB",
                                                    sname,
                                                    orig_b / 1024,
                                                    new_b / 1024
                                                ));
                                            }
                                            Ok(_) => {
                                                let _ = fs::remove_file(&target_fp);
                                            }
                                            Err(e) => {
                                                logs.push(format!("✗ Imagen '{}': {}", sname, e));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        match serde_json::to_string_pretty(&json) {
            Ok(serialized) => match fs::write(&out_path, serialized) {
                Ok(_) => logs.push(format!(
                    "✓ Colección '{}' guardada ({} capturas, {} navegadores, {} multimedia, {} imágenes, -{:.1} KB).",
                    out_name,
                    cap_changed,
                    br_changed,
                    media_changed,
                    img_changed,
                    bytes_saved as f64 / 1024.0
                )),
                Err(e) => logs.push(format!("✗ Error guardando '{}': {}", out_name, e)),
            },
            Err(e) => logs.push(format!("✗ Error serializando '{}': {}", out_name, e)),
        }
    }

    logs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recommendations::estimate_resource_usage;
    use crate::scanner::parse_ini;

    fn temp_test_dir(tag: &str) -> PathBuf {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("obss_opt_test_{}_{}", tag, ts));
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn test_update_ini_key_inserts_and_updates() {
        let dir = temp_test_dir("ini");
        let ini = dir.join("user.ini");
        fs::write(
            &ini,
            "[General]\r\nProcessPriority=Normal\r\n# keep comment\r\n[BasicWindow]\r\nExtraBrowserDocks=[]\r\n",
        )
        .unwrap();

        update_ini_key(&ini, "General", "ProcessPriority", "High").unwrap();
        update_ini_key(&ini, "General", "BrowserHWAccel", "false").unwrap();
        update_ini_key(&ini, "General", "SaveProjectors", "true").unwrap();

        let parsed = parse_ini(&ini);
        assert_eq!(parsed["General"]["ProcessPriority"], "High");
        assert_eq!(parsed["General"]["BrowserHWAccel"], "false");
        assert_eq!(parsed["General"]["SaveProjectors"], "true");
        let raw = fs::read_to_string(&ini).unwrap();
        assert!(raw.contains("# keep comment"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_set_vertical_backtrack_updates_root_and_canvas() {
        let dir = temp_test_dir("vert");
        let path = dir.join("config.json");
        fs::write(
            &path,
            r#"{"backtrack": true, "canvas": [{"width": 720, "height": 1280, "backtrack": true}]}"#,
        )
        .unwrap();

        set_vertical_backtrack(&path, false).unwrap();
        let json: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(json["backtrack"].as_bool(), Some(false));
        assert_eq!(json["canvas"][0]["backtrack"].as_bool(), Some(false));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_set_module_enabled() {
        let dir = temp_test_dir("mod");
        let path = dir.join("modules.json");
        fs::write(
            &path,
            r#"[{"module_name": "win-capture-audio", "enabled": true}, {"module_name": "vertical-canvas", "enabled": true}]"#,
        )
        .unwrap();

        set_module_enabled(&path, "win-capture-audio", false).unwrap();
        let json: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(json[0]["enabled"].as_bool(), Some(false));
        assert_eq!(json[1]["enabled"].as_bool(), Some(true));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_patch_scene_sources_and_collection_copy() {
        let dir = temp_test_dir("scene");
        let scene_path = dir.join("MiEscena.json");
        fs::write(
            &scene_path,
            r#"{
                "name": "MiEscena",
                "sources": [
                    {"id": "dshow_input", "name": "Cam", "settings": {"deactivate_when_not_showing": false, "resolution": "1920x1080"}},
                    {"id": "browser_source", "name": "Alertas", "settings": {"shutdown": false, "fps_custom": true, "fps": 60, "width": 1920, "height": 1080}}
                ]
            }"#,
        )
        .unwrap();

        let sc = SceneCollectionInfo {
            path: scene_path.clone(),
            name: "MiEscena".into(),
            scene_count: 1,
            source_count: 2,
            ..Default::default()
        };
        let report = ScanReport {
            scenes: vec![sc.clone()],
            active_scene: Some(sc),
            ..Default::default()
        };
        let opts = SceneOptOptions {
            target_mode: SceneOptTarget::CreateNewCopy,
            copy_suffix: " (OBSSOptimizer)".into(),
            deactivate_captures: true,
            capture_res_preset: MaxResPreset::P720,
            shutdown_browsers: true,
            cap_browser_fps: true,
            browser_fps_cap: 30,
            browser_res_preset: MaxResPreset::P720,
            recompress_videos_ffmpeg: false,
            recompress_images: false,
            ..Default::default()
        };

        let logs = optimize_scene_collections(&report, &opts);
        assert!(logs.iter().any(|l| l.starts_with('✓')));

        let copy_path = dir.join("MiEscena (OBSSOptimizer).json");
        assert!(copy_path.exists());
        let json: Value = serde_json::from_str(&fs::read_to_string(&copy_path).unwrap()).unwrap();
        assert_eq!(json["name"].as_str(), Some("MiEscena (OBSSOptimizer)"));
        assert_eq!(json["sources"][0]["settings"]["deactivate_when_not_showing"].as_bool(), Some(true));
        assert_eq!(json["sources"][0]["settings"]["resolution"].as_str(), Some("1280x720"));
        assert_eq!(json["sources"][1]["settings"]["shutdown"].as_bool(), Some(true));
        assert_eq!(json["sources"][1]["settings"]["fps"].as_u64(), Some(30));
        assert_eq!(json["sources"][1]["settings"]["width"].as_u64(), Some(1280));
        assert_eq!(json["sources"][1]["settings"]["height"].as_u64(), Some(720));

        // Ensure original untouched
        let orig: Value = serde_json::from_str(&fs::read_to_string(&scene_path).unwrap()).unwrap();
        assert_eq!(orig["sources"][0]["settings"]["deactivate_when_not_showing"].as_bool(), Some(false));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_resource_estimate_sanity() {
        let mut report = ScanReport::default();
        report.hardware.logical_cpus = 12;
        report.hardware.total_ram_mb = 16_000;
        report.obs.output_summary.base_res = "1600×900".into();
        report.obs.output_summary.fps = "60 fps".into();
        report.obs.output_summary.encoder = "amd_amf_h264".into();
        report.obs.output_summary.bitrate_kbps = "6000 kbps".into();
        report.obs.output_summary.vertical_enabled = true;
        report.obs.output_summary.vertical_bitrate = "4000 kbps".into();
        report.obs.browser_hw_accel = Some(false);
        let est = estimate_resource_usage(&report);
        assert!(est.cpu_pct > 1.0 && est.cpu_pct < 100.0);
        assert!(est.ram_mb > 300);
        assert!((est.upload_mbps - 10.32).abs() < 0.05);
        assert!(!est.breakdown.is_empty());
    }
}
