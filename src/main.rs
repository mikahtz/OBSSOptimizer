#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod models;
mod optimizer;
mod recommendations;
mod scanner;
mod ui;

use eframe::egui;

/// Embedded SSuite icon shared by window icon and top bar logo.
pub const ICON_PNG: &[u8] = include_bytes!("../assets/obss_256.png");

fn main() -> eframe::Result<()> {
    // Optional CLI diagnostic mode: `OBSSOptimizer --scan`
    if std::env::args().any(|a| a == "--scan") {
        let report = scanner::run_full_scan();
        println!("OBSSOptimizer Scan Report ({})", report.timestamp);
        println!("Score: {}/100", report.score);
        println!("Hardware: {} threads, {} MB RAM (low_end={})", report.hardware.logical_cpus, report.hardware.total_ram_mb, report.hardware.is_low_end);
        println!("OBS dir: {}", report.obs.obs_dir.display());
        println!("Profile: {} | Scene: {}", report.obs.active_profile, report.obs.active_scene_collection);
        println!("ProcessPriority={} | BrowserHWAccel={:?} | SaveProjectors={:?} | VerticalBacktrack={:?}",
            report.obs.process_priority, report.obs.browser_hw_accel, report.obs.save_projectors, report.obs.vertical_backtrack_enabled);
        println!("Windows: RUNASADMIN={} | GameDVR={:?} | MMCSS={:?} | USB_AC={:?}",
            report.windows.obs_run_as_admin, report.windows.game_dvr_enabled, report.windows.network_throttling_index, report.windows.usb_selective_suspend_ac);
        println!("Estimated usage [{}]: CPU ~{:.1}% | RAM ~{} MB ({:.1}%) | GPU ~{:.0}% | VRAM ~{} MB | Upload ~{:.1} Mbps",
            report.estimate.level_label, report.estimate.cpu_pct, report.estimate.ram_mb, report.estimate.ram_pct_of_pc,
            report.estimate.gpu_pct, report.estimate.vram_mb, report.estimate.upload_mbps);
        for b in &report.estimate.breakdown {
            println!("  - {}: CPU ~{:.1}% | RAM ~{} MB | VRAM ~{} MB", b.label, b.cpu_pct, b.ram_mb, b.vram_mb);
        }
        println!("Recommendations ({}):", report.recommendations.len());
        for r in &report.recommendations {
            let status = if r.already_applied { "OK" } else { "PENDING" };
            println!("  [{}][{}] {} ({} -> {})", status, r.severity.label(), r.title, r.current_value, r.recommended_value);
        }
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("OBSSOptimizer · SSuite")
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([920.0, 620.0]);

    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "OBSSOptimizer",
        options,
        Box::new(|cc| Ok(Box::new(ui::ObssOptimizerApp::new(cc)))),
    )
}
