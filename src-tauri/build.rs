use std::env;
use std::fs;
use std::path::Path;

fn main() {
    tauri_build::build();
    
    // Copy fpcalc.exe to the output directory
    let out_dir = env::var("OUT_DIR").unwrap();
    let target_dir = Path::new(&out_dir).ancestors().nth(3).unwrap();
    
    // Try both debug and release directories
    let debug_dir = target_dir.join("debug");
    let release_dir = target_dir.join("release");
    
    let fpcalc_src = Path::new("vendor/windows/fpcalc.exe");
    
    if fpcalc_src.exists() {
        // Copy to debug directory
        if debug_dir.exists() {
            let fpcalc_dst = debug_dir.join("fpcalc.exe");
            if let Err(e) = fs::copy(fpcalc_src, fpcalc_dst) {
                eprintln!("Failed to copy fpcalc.exe to debug: {}", e);
            } else {
                println!("Successfully copied fpcalc.exe to debug directory");
            }
        }
        
        // Copy to release directory
        if release_dir.exists() {
            let fpcalc_dst = release_dir.join("fpcalc.exe");
            if let Err(e) = fs::copy(fpcalc_src, fpcalc_dst) {
                eprintln!("Failed to copy fpcalc.exe to release: {}", e);
            } else {
                println!("Successfully copied fpcalc.exe to release directory");
            }
        }
    } else {
        eprintln!("fpcalc.exe not found at vendor/windows/fpcalc.exe");
    }
}
