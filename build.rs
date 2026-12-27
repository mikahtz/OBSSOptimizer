use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/obss.rc");
    println!("cargo:rerun-if-changed=assets/obss.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set"));
    let rc_file = manifest_dir.join("assets").join("obss.rc");
    let res_obj = out_dir.join("obss_res.o");

    let status = Command::new("windres")
        .arg(&rc_file)
        .arg("-I")
        .arg(manifest_dir.join("assets"))
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&res_obj)
        .status()
        .expect("Failed to execute windres.exe");

    assert!(status.success(), "windres failed to compile obss.rc");
    println!("cargo:rustc-link-arg={}", res_obj.display());
}
