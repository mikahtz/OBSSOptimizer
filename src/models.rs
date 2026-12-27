use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecCategory {
    ObsGlobal,
    Escenas,
    Plugins,
    Multimedia,
    Windows,
}

impl RecCategory {
    pub fn label(&self) -> &'static str {
        match self {
            RecCategory::ObsGlobal => "OBS Global",
            RecCategory::Escenas => "Escenas y Fuentes",
            RecCategory::Plugins => "Plugins",
            RecCategory::Multimedia => "Multimedia",
            RecCategory::Windows => "Windows",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Critico,
    Alto,
    Medio,
    Opcional,
}

impl Severity {
    pub fn label(&self) -> &'static str {
        match self {
            Severity::Critico => "CRÍTICO",
            Severity::Alto => "ALTO",
            Severity::Medio => "MEDIO",
            Severity::Opcional => "OPCIONAL",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecAction {
    SetObsProcessPriorityHigh,
    DisableBrowserHwAccel,
    EnableSaveProjectors,
    DisableVerticalBacktrack,
    DisableLegacyWinCaptureAudioModule,
    DeactivateCaptureDevicesWhenHidden,
    ShutdownBrowserSourcesWhenHidden,
    CapBrowserSourcesFps(u32),
    RemoveDuplicatePluginFiles,
    EnableObsRunAsAdmin,
    DisableGameDvr,
    OptimizeMmcssNetwork,
    DisableUsbSelectiveSuspend,
    AddDefenderExclusions,
    ExpandPagefileRecommended,
    OptimizeHeavyMedia,
    ManageExtraBrowserDocks,
    ManualHint,
}

#[derive(Debug, Clone)]
pub struct Recommendation {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: RecCategory,
    pub severity: Severity,
    pub current_value: String,
    pub recommended_value: String,
    pub impact: String,
    pub requires_admin: bool,
    pub already_applied: bool,
    pub selected: bool,
    pub action: RecAction,
}

#[derive(Debug, Clone, Default)]
pub struct HardwareInfo {
    pub logical_cpus: usize,
    pub total_ram_mb: u64,
    pub available_ram_mb: u64,
    pub is_low_end: bool,
    pub is_admin: bool,
    pub obs_running: bool,
    pub ffmpeg_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct OutputSummary {
    pub profile_name: String,
    pub base_res: String,
    pub output_res: String,
    pub fps: String,
    pub output_mode: String,
    pub encoder: String,
    pub bitrate_kbps: String,
    pub vertical_enabled: bool,
    pub vertical_res: String,
    pub vertical_bitrate: String,
}

#[derive(Debug, Clone, Default)]
pub struct ObsGlobalConfig {
    pub obs_dir: PathBuf,
    pub obs_exe_path: Option<PathBuf>,
    pub user_ini_path: Option<PathBuf>,
    pub global_ini_path: Option<PathBuf>,
    pub basic_ini_path: Option<PathBuf>,
    pub vertical_config_path: Option<PathBuf>,
    pub modules_json_path: Option<PathBuf>,
    pub active_profile: String,
    pub active_scene_collection: String,
    pub process_priority: String,
    pub browser_hw_accel: Option<bool>,
    pub save_projectors: Option<bool>,
    pub extra_browser_docks: Vec<String>,
    pub vertical_backtrack_enabled: Option<bool>,
    pub win_capture_audio_module_enabled: Option<bool>,
    pub output_summary: OutputSummary,
}

#[derive(Debug, Clone)]
pub struct CaptureSourceInfo {
    pub name: String,
    pub id: String,
    pub scene_file: PathBuf,
    pub deactivate_when_not_showing: bool,
    pub resolution: String,
    pub fps_hint: String,
}

#[derive(Debug, Clone)]
pub struct BrowserSourceInfo {
    pub name: String,
    pub scene_file: PathBuf,
    pub url: String,
    pub width: u64,
    pub height: u64,
    pub fps: u64,
    pub fps_custom: bool,
    pub shutdown: bool,
    pub restart_when_active: bool,
}

#[derive(Debug, Clone)]
pub struct MediaSourceInfo {
    pub name: String,
    pub scene_file: PathBuf,
    pub file_path: PathBuf,
    pub exists: bool,
    pub size_kb: u64,
    pub is_webm: bool,
    pub hw_decode: bool,
    pub close_when_inactive: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SceneCollectionInfo {
    pub path: PathBuf,
    pub name: String,
    pub scene_count: usize,
    pub source_count: usize,
    pub capture_sources: Vec<CaptureSourceInfo>,
    pub browser_sources: Vec<BrowserSourceInfo>,
    pub media_sources: Vec<MediaSourceInfo>,
    pub legacy_win_capture_audio_sources: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct PluginAudit {
    pub duplicate_files: Vec<PathBuf>,
    pub stale_old_files: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct LogAudit {
    pub latest_log: Option<PathBuf>,
    pub d3d11_priority_failed: bool,
    pub rendering_lag_frames: u64,
    pub encoding_lag_frames: u64,
    pub max_audio_buffering_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub struct WindowsObsSettings {
    pub obs_run_as_admin: bool,
    pub game_dvr_enabled: Option<bool>,
    pub app_capture_enabled: Option<bool>,
    pub network_throttling_index: Option<u32>,
    pub system_responsiveness: Option<u32>,
    pub usb_selective_suspend_ac: Option<u32>,
    pub pagefile_mb_min: Option<u64>,
    pub pagefile_mb_max: Option<u64>,
    pub defender_obs_excluded: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct ResourceBreakdownItem {
    pub label: String,
    pub cpu_pct: f32,
    pub ram_mb: u64,
    pub vram_mb: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ResourceEstimate {
    pub cpu_pct: f32,
    pub ram_mb: u64,
    pub ram_pct_of_pc: f32,
    pub vram_mb: u64,
    pub gpu_pct: f32,
    pub upload_mbps: f32,
    pub level_label: String,
    pub breakdown: Vec<ResourceBreakdownItem>,
}

#[derive(Debug, Clone, Default)]
pub struct ScanReport {
    pub timestamp: String,
    pub hardware: HardwareInfo,
    pub obs: ObsGlobalConfig,
    pub scenes: Vec<SceneCollectionInfo>,
    pub active_scene: Option<SceneCollectionInfo>,
    pub plugins: PluginAudit,
    pub logs: LogAudit,
    pub windows: WindowsObsSettings,
    pub recommendations: Vec<Recommendation>,
    pub score: u32,
    pub estimate: ResourceEstimate,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct BackupEntry {
    pub name: String,
    pub path: PathBuf,
    pub file_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneOptTarget {
    OverwriteCurrent,
    CreateNewCopy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaxResPreset {
    KeepOriginal,
    P720,
    P540,
    P480,
}

impl MaxResPreset {
    pub fn label(&self) -> &'static str {
        match self {
            MaxResPreset::KeepOriginal => "Mantener original",
            MaxResPreset::P720 => "Máx 1280×720",
            MaxResPreset::P540 => "Máx 960×540",
            MaxResPreset::P480 => "Máx 854×480",
        }
    }

    pub fn dims(&self) -> Option<(u64, u64)> {
        match self {
            MaxResPreset::KeepOriginal => None,
            MaxResPreset::P720 => Some((1280, 720)),
            MaxResPreset::P540 => Some((960, 540)),
            MaxResPreset::P480 => Some((854, 480)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SceneOptOptions {
    pub target_mode: SceneOptTarget,
    pub copy_suffix: String,
    pub optimize_all_collections: bool,
    pub selected_collection_idx: usize,
    pub deactivate_captures: bool,
    pub capture_res_preset: MaxResPreset,
    pub shutdown_browsers: bool,
    pub cap_browser_fps: bool,
    pub browser_fps_cap: u32,
    pub browser_res_preset: MaxResPreset,
    pub close_inactive_media: bool,
    pub recompress_videos_ffmpeg: bool,
    pub video_target_fps: u32,
    pub video_max_res: MaxResPreset,
    pub video_crf: u32,
    pub recompress_images: bool,
    pub image_max_width: u32,
    pub image_min_kb: u64,
}

impl Default for SceneOptOptions {
    fn default() -> Self {
        Self {
            target_mode: SceneOptTarget::CreateNewCopy,
            copy_suffix: " (OBSSOptimizer)".to_string(),
            optimize_all_collections: false,
            selected_collection_idx: 0,
            deactivate_captures: true,
            capture_res_preset: MaxResPreset::KeepOriginal,
            shutdown_browsers: true,
            cap_browser_fps: true,
            browser_fps_cap: 30,
            browser_res_preset: MaxResPreset::KeepOriginal,
            close_inactive_media: true,
            recompress_videos_ffmpeg: true,
            video_target_fps: 30,
            video_max_res: MaxResPreset::P480,
            video_crf: 26,
            recompress_images: true,
            image_max_width: 1280,
            image_min_kb: 400,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TuningSettings {
    pub process_priority: String,
    pub browser_hw_accel: bool,
    pub save_projectors: bool,
    pub vertical_backtrack: bool,
    pub browser_fps_cap: u32,
    pub unlock_output_info: bool,
    pub win_run_as_admin: bool,
    pub win_game_dvr_off: bool,
    pub win_mmcss_optimize: bool,
    pub win_system_responsiveness: u32,
    pub win_usb_suspend_off: bool,
    pub win_defender_exclusions: bool,
}

impl Default for TuningSettings {
    fn default() -> Self {
        Self {
            process_priority: "High".to_string(),
            browser_hw_accel: false,
            save_projectors: true,
            vertical_backtrack: false,
            browser_fps_cap: 30,
            unlock_output_info: false,
            win_run_as_admin: true,
            win_game_dvr_off: true,
            win_mmcss_optimize: true,
            win_system_responsiveness: 10,
            win_usb_suspend_off: true,
            win_defender_exclusions: true,
        }
    }
}
