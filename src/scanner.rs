use crate::models::*;
use crate::recommendations::build_recommendations;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn run_full_scan() -> ScanReport {
    let mut report = ScanReport {
        timestamp: current_timestamp_label(),
        ..Default::default()
    };

    report.hardware = scan_hardware();
    report.obs = scan_obs_global();
    report.scenes = scan_scene_collections(&report.obs.obs_dir);
    if !report.obs.active_scene_collection.is_empty() {
        report.active_scene = report
            .scenes
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(&report.obs.active_scene_collection))
            .cloned();
    }
    if report.active_scene.is_none() {
        report.active_scene = report.scenes.first().cloned();
    }
    report.plugins = scan_plugins();
    report.logs = scan_latest_log(&report.obs.obs_dir);
    report.windows = scan_windows_settings(report.obs.obs_exe_path.as_deref());

    if !report.obs.obs_dir.exists() {
        report
            .warnings
            .push("No se encontró la carpeta de configuración de OBS (%APPDATA%\\obs-studio).".into());
    }
    if report.hardware.obs_running {
        report.warnings.push(
            "OBS Studio (obs64.exe) está en ejecución. Ciérralo antes de aplicar cambios en sus archivos para evitar que OBS los sobrescriba al salir."
                .into(),
        );
    }

    let (recs, score) = build_recommendations(&report);
    report.recommendations = recs;
    report.score = score;
    report.estimate = crate::recommendations::estimate_resource_usage(&report);
    report
}

fn current_timestamp_label() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Simple UTC-independent label formatted nicely via PowerShell isn't needed; use epoch fallback
    let mins = (secs / 60) % 60;
    let hours = (secs / 3600) % 24;
    let s = secs % 60;
    format!("{:02}:{:02}:{:02} UTC", hours, mins, s)
}

fn hidden_cmd(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

fn scan_hardware() -> HardwareInfo {
    let logical_cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let (total_ram_mb, available_ram_mb) = query_memory_mb();
    let is_low_end = logical_cpus <= 12 && total_ram_mb <= 18_432;
    let is_admin = check_is_admin();
    let obs_running = is_process_running("obs64.exe");
    let ffmpeg_path = find_ffmpeg();

    HardwareInfo {
        logical_cpus,
        total_ram_mb,
        available_ram_mb,
        is_low_end,
        is_admin,
        obs_running,
        ffmpeg_path,
    }
}

#[cfg(windows)]
fn query_memory_mb() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status) != 0 {
            let total = status.ullTotalPhys / (1024 * 1024);
            let avail = status.ullAvailPhys / (1024 * 1024);
            return (total, avail);
        }
    }
    (0, 0)
}

#[cfg(not(windows))]
fn query_memory_mb() -> (u64, u64) {
    (0, 0)
}

fn check_is_admin() -> bool {
    let out = hidden_cmd("net").arg("session").output();
    matches!(out, Ok(o) if o.status.success())
}

fn is_process_running(exe_name: &str) -> bool {
    let out = hidden_cmd("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {}", exe_name), "/NH"])
        .output();
    if let Ok(o) = out {
        let s = String::from_utf8_lossy(&o.stdout).to_lowercase();
        return s.contains(&exe_name.to_lowercase());
    }
    false
}

fn find_ffmpeg() -> Option<PathBuf> {
    if let Ok(o) = hidden_cmd("where").arg("ffmpeg").output() {
        if o.status.success() {
            let txt = String::from_utf8_lossy(&o.stdout);
            if let Some(line) = txt.lines().next() {
                let p = PathBuf::from(line.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    let candidates = [
        r"C:\ffmpeg\bin\ffmpeg.exe",
        r"C:\Program Files\ffmpeg\bin\ffmpeg.exe",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }
    // Check WinGet packages folder
    if let Some(local_app) = std::env::var_os("LOCALAPPDATA") {
        let winget_pkgs = PathBuf::from(local_app)
            .join("Microsoft")
            .join("WinGet")
            .join("Packages");
        if winget_pkgs.exists() {
            if let Ok(entries) = fs::read_dir(&winget_pkgs) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_lowercase();
                    if name.contains("ffmpeg") {
                        if let Some(found) = find_file_recursive(&e.path(), "ffmpeg.exe", 4) {
                            return Some(found);
                        }
                    }
                }
            }
        }
    }
    None
}

fn find_file_recursive(dir: &Path, target: &str, max_depth: usize) -> Option<PathBuf> {
    if max_depth == 0 {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_file() {
            if p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case(target))
                .unwrap_or(false)
            {
                return Some(p);
            }
        } else if p.is_dir() {
            if let Some(found) = find_file_recursive(&p, target, max_depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn find_obs_exe() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files\obs-studio\bin\64bit\obs64.exe",
        r"C:\Program Files (x86)\obs-studio\bin\64bit\obs64.exe",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

pub fn parse_ini(path: &Path) -> HashMap<String, HashMap<String, String>> {
    let mut sections: HashMap<String, HashMap<String, String>> = HashMap::new();
    let Ok(content) = fs::read_to_string(path) else {
        return sections;
    };
    let mut current_section = String::new();
    for raw_line in content.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            current_section = rest.trim().to_string();
            sections.entry(current_section.clone()).or_default();
        } else if let Some((k, v)) = line.split_once('=') {
            sections
                .entry(current_section.clone())
                .or_default()
                .insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    sections
}

fn get_ini<'a>(
    ini: &'a HashMap<String, HashMap<String, String>>,
    section: &str,
    key: &str,
) -> Option<&'a str> {
    ini.get(section).and_then(|m| m.get(key)).map(|s| s.as_str())
}

fn scan_obs_global() -> ObsGlobalConfig {
    let obs_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("obs-studio");

    let mut cfg = ObsGlobalConfig {
        obs_dir: obs_dir.clone(),
        obs_exe_path: find_obs_exe(),
        process_priority: "Normal".into(),
        ..Default::default()
    };

    let user_ini_path = obs_dir.join("user.ini");
    let global_ini_path = obs_dir.join("global.ini");
    if user_ini_path.exists() {
        cfg.user_ini_path = Some(user_ini_path.clone());
    }
    if global_ini_path.exists() {
        cfg.global_ini_path = Some(global_ini_path.clone());
    }

    let primary_ini = if user_ini_path.exists() {
        parse_ini(&user_ini_path)
    } else {
        parse_ini(&global_ini_path)
    };
    let fallback_ini = if user_ini_path.exists() && global_ini_path.exists() {
        parse_ini(&global_ini_path)
    } else {
        HashMap::new()
    };

    if let Some(v) = get_ini(&primary_ini, "General", "ProcessPriority")
        .or_else(|| get_ini(&fallback_ini, "General", "ProcessPriority"))
    {
        cfg.process_priority = v.to_string();
    }
    if let Some(v) = get_ini(&primary_ini, "General", "BrowserHWAccel")
        .or_else(|| get_ini(&fallback_ini, "General", "BrowserHWAccel"))
    {
        cfg.browser_hw_accel = Some(v.eq_ignore_ascii_case("true"));
    }
    if let Some(v) = get_ini(&primary_ini, "General", "SaveProjectors")
        .or_else(|| get_ini(&fallback_ini, "General", "SaveProjectors"))
    {
        cfg.save_projectors = Some(v.eq_ignore_ascii_case("true"));
    }
    if let Some(v) = get_ini(&primary_ini, "Basic", "ProfileDir")
        .or_else(|| get_ini(&primary_ini, "Basic", "Profile"))
        .or_else(|| get_ini(&fallback_ini, "Basic", "ProfileDir"))
    {
        cfg.active_profile = v.to_string();
    }
    if let Some(v) = get_ini(&primary_ini, "Basic", "SceneCollection")
        .or_else(|| get_ini(&fallback_ini, "Basic", "SceneCollection"))
    {
        cfg.active_scene_collection = v.to_string();
    }

    if let Some(docks_raw) = get_ini(&primary_ini, "BasicWindow", "ExtraBrowserDocks")
        .or_else(|| get_ini(&fallback_ini, "BasicWindow", "ExtraBrowserDocks"))
    {
        let unescaped = docks_raw.replace("\\\"", "\"").replace("\\\\", "\\");
        if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&unescaped) {
            for d in arr {
                if let Some(title) = d.get("title").and_then(|t| t.as_str()) {
                    cfg.extra_browser_docks.push(title.to_string());
                }
            }
        }
    }

    // Active profile basic.ini
    let profiles_dir = obs_dir.join("basic").join("profiles");
    let mut basic_ini_path = profiles_dir.join(&cfg.active_profile).join("basic.ini");
    if !basic_ini_path.exists() {
        if let Ok(entries) = fs::read_dir(&profiles_dir) {
            for e in entries.flatten() {
                let candidate = e.path().join("basic.ini");
                if candidate.exists() {
                    basic_ini_path = candidate;
                    break;
                }
            }
        }
    }
    if basic_ini_path.exists() {
        let basic = parse_ini(&basic_ini_path);
        cfg.basic_ini_path = Some(basic_ini_path.clone());
        let base_cx = get_ini(&basic, "Video", "BaseCX").unwrap_or("1920");
        let base_cy = get_ini(&basic, "Video", "BaseCY").unwrap_or("1080");
        let out_cx = get_ini(&basic, "Video", "OutputCX").unwrap_or(base_cx);
        let out_cy = get_ini(&basic, "Video", "OutputCY").unwrap_or(base_cy);
        let fps = get_ini(&basic, "Video", "FPSCommon")
            .or_else(|| get_ini(&basic, "Video", "FPSInt"))
            .unwrap_or("60");
        let mode = get_ini(&basic, "Output", "Mode").unwrap_or("Simple");
        let enc = get_ini(&basic, "AdvOut", "Encoder")
            .or_else(|| get_ini(&basic, "SimpleOutput", "StreamEncoder"))
            .unwrap_or("N/A");
        let bitrate = get_ini(&basic, "SimpleOutput", "VBitrate")
            .or_else(|| get_ini(&basic, "AdvOut", "VBitrate"))
            .unwrap_or("—");

        cfg.output_summary = OutputSummary {
            profile_name: cfg.active_profile.clone(),
            base_res: format!("{}×{}", base_cx, base_cy),
            output_res: format!("{}×{}", out_cx, out_cy),
            fps: format!("{} fps", fps),
            output_mode: mode.to_string(),
            encoder: enc.to_string(),
            bitrate_kbps: if bitrate == "—" {
                "En streamEncoder.json".to_string()
            } else {
                format!("{} kbps", bitrate)
            },
            ..Default::default()
        };
    }

    // Aitum Vertical Canvas config.json
    let vert_path = obs_dir
        .join("plugin_config")
        .join("vertical-canvas")
        .join("config.json");
    if vert_path.exists() {
        cfg.vertical_config_path = Some(vert_path.clone());
        if let Ok(txt) = fs::read_to_string(&vert_path) {
            if let Ok(json) = serde_json::from_str::<Value>(&txt) {
                let first_canvas = json
                    .get("canvas")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.first());
                let top_bt = json.get("backtrack").and_then(|v| v.as_bool());
                let canvas_bt = first_canvas
                    .and_then(|c| c.get("backtrack"))
                    .and_then(|v| v.as_bool());
                cfg.vertical_backtrack_enabled = match (top_bt, canvas_bt) {
                    (Some(a), Some(b)) => Some(a || b),
                    (Some(a), None) => Some(a),
                    (None, Some(b)) => Some(b),
                    (None, None) => Some(false),
                };
                cfg.output_summary.vertical_enabled = true;
                let w = first_canvas
                    .and_then(|c| c.get("width"))
                    .or_else(|| json.get("width"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1080);
                let h = first_canvas
                    .and_then(|c| c.get("height"))
                    .or_else(|| json.get("height"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1920);
                cfg.output_summary.vertical_res = format!("{}×{}", w, h);
                if let Some(br) = first_canvas
                    .and_then(|c| c.get("streaming_video_bitrate"))
                    .and_then(|v| v.as_u64())
                {
                    cfg.output_summary.vertical_bitrate = format!("{} kbps", br);
                } else if let Some(br) = first_canvas
                    .and_then(|c| c.get("stream_encoder_settings"))
                    .and_then(|s| s.get("bitrate"))
                    .and_then(|v| v.as_u64())
                {
                    cfg.output_summary.vertical_bitrate = format!("{} kbps", br);
                } else {
                    cfg.output_summary.vertical_bitrate = "Perfil OBS".into();
                }
            }
        }
    }

    // plugin_manager/modules.json
    let modules_path = obs_dir.join("plugin_manager").join("modules.json");
    if modules_path.exists() {
        cfg.modules_json_path = Some(modules_path.clone());
        if let Ok(txt) = fs::read_to_string(&modules_path) {
            if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&txt) {
                for m in arr {
                    let name = m
                        .get("module_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    if name.eq_ignore_ascii_case("win-capture-audio") {
                        cfg.win_capture_audio_module_enabled =
                            m.get("enabled").and_then(|v| v.as_bool());
                    }
                }
            }
        }
    }

    cfg
}

fn scan_scene_collections(obs_dir: &Path) -> Vec<SceneCollectionInfo> {
    let mut result = Vec::new();
    let scenes_dir = obs_dir.join("basic").join("scenes");
    let Ok(entries) = fs::read_dir(scenes_dir) else {
        return result;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(txt) = fs::read_to_string(&p) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<Value>(&txt) else {
            continue;
        };
        let name = json
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| p.file_stem().and_then(|s| s.to_str()).unwrap_or("Escena"))
            .to_string();

        let mut info = SceneCollectionInfo {
            path: p.clone(),
            name,
            ..Default::default()
        };

        if let Some(sources) = json.get("sources").and_then(|v| v.as_array()) {
            info.source_count = sources.len();
            for s in sources {
                let id = s.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let sname = s.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                let settings = s.get("settings");
                match id {
                    "scene" | "vertical_canvas_scene" => info.scene_count += 1,
                    "dshow_input" => {
                        let deact = settings
                            .and_then(|st| st.get("deactivate_when_not_showing"))
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let res = settings
                            .and_then(|st| st.get("resolution"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("Por defecto")
                            .to_string();
                        let fps_hint = settings
                            .and_then(|st| st.get("frame_interval"))
                            .and_then(|v| v.as_i64())
                            .map(|fi| {
                                if fi > 0 {
                                    format!("{} fps", (10_000_000.0 / fi as f64).round() as u32)
                                } else {
                                    "Auto".into()
                                }
                            })
                            .unwrap_or_else(|| "Auto".into());
                        info.capture_sources.push(CaptureSourceInfo {
                            name: sname.to_string(),
                            id: id.to_string(),
                            scene_file: p.clone(),
                            deactivate_when_not_showing: deact,
                            resolution: res,
                            fps_hint,
                        });
                    }
                    "browser_source" => {
                        let url = settings
                            .and_then(|st| st.get("url"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let width = settings
                            .and_then(|st| st.get("width"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(800);
                        let height = settings
                            .and_then(|st| st.get("height"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(600);
                        let fps = settings
                            .and_then(|st| st.get("fps"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(30);
                        let fps_custom = settings
                            .and_then(|st| st.get("fps_custom"))
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let shutdown = settings
                            .and_then(|st| st.get("shutdown"))
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let restart = settings
                            .and_then(|st| st.get("restart_when_active"))
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        info.browser_sources.push(BrowserSourceInfo {
                            name: sname.to_string(),
                            scene_file: p.clone(),
                            url,
                            width,
                            height,
                            fps,
                            fps_custom,
                            shutdown,
                            restart_when_active: restart,
                        });
                    }
                    "ffmpeg_source" => {
                        let raw_path = settings
                            .and_then(|st| st.get("local_file"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if !raw_path.is_empty() {
                            let fp = PathBuf::from(raw_path);
                            let exists = fp.exists();
                            let size_kb = fs::metadata(&fp).map(|m| m.len() / 1024).unwrap_or(0);
                            let is_webm = fp
                                .extension()
                                .and_then(|e| e.to_str())
                                .map(|e| e.eq_ignore_ascii_case("webm"))
                                .unwrap_or(false);
                            let hw_decode = settings
                                .and_then(|st| st.get("hw_decode"))
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            let close_when_inactive = settings
                                .and_then(|st| st.get("close_when_inactive"))
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            info.media_sources.push(MediaSourceInfo {
                                name: sname.to_string(),
                                scene_file: p.clone(),
                                file_path: fp,
                                exists,
                                size_kb,
                                is_webm,
                                hw_decode,
                                close_when_inactive,
                            });
                        }
                    }
                    "audio_application_capture" | "win_capture_audio_source" => {
                        info.legacy_win_capture_audio_sources.push(sname.to_string());
                    }
                    _ => {}
                }
            }
        }
        result.push(info);
    }
    result
}

fn scan_plugins() -> PluginAudit {
    let mut audit = PluginAudit::default();
    let pf_plugins = Path::new(r"C:\Program Files\obs-studio\obs-plugins\64bit");
    let pd_plugins = Path::new(r"C:\ProgramData\obs-studio\plugins");

    // Check duplicate vertical-canvas in Program Files when ProgramData also has it
    let pd_vert = pd_plugins.join("vertical-canvas");
    if pd_vert.exists() {
        for fname in ["vertical-canvas.dll", "vertical-canvas.pdb"] {
            let dup = pf_plugins.join(fname);
            if dup.exists() {
                audit.duplicate_files.push(dup);
            }
        }
    }

    // Check stale *.old files inside ProgramData\obs-studio\plugins
    if pd_plugins.exists() {
        collect_old_files(pd_plugins, &mut audit.stale_old_files);
    }

    audit
}

fn collect_old_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_old_files(&p, out);
        } else if let Some(ext) = p.extension().and_then(|x| x.to_str()) {
            if ext.eq_ignore_ascii_case("old") {
                out.push(p);
            }
        }
    }
}

fn scan_latest_log(obs_dir: &Path) -> LogAudit {
    let mut audit = LogAudit::default();
    let logs_dir = obs_dir.join("logs");
    let Ok(entries) = fs::read_dir(logs_dir) else {
        return audit;
    };
    let mut logs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("txt"))
        .collect();
    logs.sort();
    let Some(latest) = logs.pop() else {
        return audit;
    };
    let Ok(txt) = fs::read_to_string(&latest) else {
        audit.latest_log = Some(latest);
        return audit;
    };
    audit.latest_log = Some(latest);

    for line in txt.lines() {
        if line.contains("D3D11 GPU priority setup failed") {
            audit.d3d11_priority_failed = true;
        }
        if line.contains("adding") && line.contains("ms of audio buffering") {
            if let Some(pos) = line.find("adding ") {
                let rest = &line[pos + 7..];
                if let Some(num_str) = rest.split_whitespace().next() {
                    if let Ok(ms) = num_str.parse::<u64>() {
                        audit.max_audio_buffering_ms = audit.max_audio_buffering_ms.max(ms);
                    }
                }
            }
        }
        if line.contains("Output 'adv_stream'") || line.contains("rendering lag") {
            if let Some(n) = extract_number_before(line, "frames lagged") {
                audit.rendering_lag_frames = audit.rendering_lag_frames.max(n);
            }
            if let Some(n) = extract_number_after(line, "rendering lag:") {
                audit.rendering_lag_frames = audit.rendering_lag_frames.max(n);
            }
        }
        if line.contains("encoding lag") {
            if let Some(n) = extract_number_after(line, "encoding lag:") {
                audit.encoding_lag_frames = audit.encoding_lag_frames.max(n);
            }
        }
    }
    audit
}

fn extract_number_before(line: &str, marker: &str) -> Option<u64> {
    let idx = line.find(marker)?;
    let before = line[..idx].trim_end();
    before
        .split_whitespace()
        .last()?
        .replace(',', "")
        .parse::<u64>()
        .ok()
}

fn extract_number_after(line: &str, marker: &str) -> Option<u64> {
    let idx = line.find(marker)?;
    let after = line[idx + marker.len()..].trim_start();
    let token = after.split(|c: char| !c.is_ascii_digit()).next()?;
    token.parse::<u64>().ok()
}

fn reg_query_value(key: &str, value_name: &str) -> Option<String> {
    let out = hidden_cmd("reg")
        .args(["query", key, "/v", value_name])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let txt = String::from_utf8_lossy(&out.stdout);
    for line in txt.lines() {
        let trimmed = line.trim();
        if trimmed.to_lowercase().starts_with(&value_name.to_lowercase()) {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() >= 3 {
                return Some(parts[2..].join(" "));
            }
        }
    }
    None
}

fn parse_reg_dword(val: Option<String>) -> Option<u32> {
    let s = val?;
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u32>().ok()
    }
}

fn scan_windows_settings(obs_exe: Option<&Path>) -> WindowsObsSettings {
    let mut w = WindowsObsSettings::default();

    if let Some(exe) = obs_exe {
        let exe_str = exe.to_string_lossy();
        if let Some(v) = reg_query_value(
            r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers",
            &exe_str,
        ) {
            w.obs_run_as_admin = v.to_uppercase().contains("RUNASADMIN");
        }
    }

    w.game_dvr_enabled = parse_reg_dword(reg_query_value(
        r"HKCU\System\GameConfigStore",
        "GameDVR_Enabled",
    ))
    .map(|v| v != 0);

    w.app_capture_enabled = parse_reg_dword(reg_query_value(
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR",
        "AppCaptureEnabled",
    ))
    .map(|v| v != 0);

    w.network_throttling_index = parse_reg_dword(reg_query_value(
        r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
        "NetworkThrottlingIndex",
    ));

    w.system_responsiveness = parse_reg_dword(reg_query_value(
        r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
        "SystemResponsiveness",
    ));

    // Pagefile
    if let Some(pf) = reg_query_value(
        r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management",
        "PagingFiles",
    ) {
        let parts: Vec<&str> = pf.split_whitespace().collect();
        if parts.len() >= 3 {
            w.pagefile_mb_min = parts[1].parse::<u64>().ok();
            w.pagefile_mb_max = parts[2].parse::<u64>().ok();
        }
    }

    // USB Selective Suspend (AC)
    if let Ok(o) = hidden_cmd("powercfg")
        .args(["/q", "SCHEME_CURRENT", "2a737441-1930-4402-8d77-b2bebba308a3", "48e6b7a6-50f5-4782-a5d4-53bb8f07e226"])
        .output()
    {
        if o.status.success() {
            let txt = String::from_utf8_lossy(&o.stdout);
            for line in txt.lines() {
                if line.contains("0x00000000") && (line.contains("AC") || line.contains("corriente alterna")) {
                    w.usb_selective_suspend_ac = Some(0);
                    break;
                }
                if line.contains("0x00000001") && (line.contains("AC") || line.contains("corriente alterna")) {
                    w.usb_selective_suspend_ac = Some(1);
                    break;
                }
            }
        }
    }

    // Windows Defender exclusion check (live if Admin, else check verified receipt written by elevated script)
    if let Ok(o) = hidden_cmd("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "(Get-MpPreference).ExclusionProcess -join ';'",
        ])
        .output()
    {
        if o.status.success() {
            let s = String::from_utf8_lossy(&o.stdout).to_lowercase();
            let trimmed = s.trim();
            let blocked_by_uac = trimmed.contains("n/a:")
                || trimmed.contains("must be an administrator")
                || trimmed.contains("administrador");
            if !blocked_by_uac && !trimmed.is_empty() {
                w.defender_obs_excluded = Some(trimmed.contains("obs64.exe"));
            }
        }
    }
    if w.defender_obs_excluded.is_none() {
        let receipt = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("OBSSOptimizer")
            .join("admin_status.json");
        if let Ok(txt) = fs::read_to_string(receipt) {
            if let Ok(json) = serde_json::from_str::<Value>(&txt) {
                if let Some(val) = json.get("defender_obs_excluded").and_then(|v| v.as_bool()) {
                    w.defender_obs_excluded = Some(val);
                }
            }
        }
    }

    w
}
