use std::{path::Path, process::Command};
use eyre::{bail, eyre, Result};
use serde::Deserialize;

use super::Fingerprint;

#[derive(Debug, Deserialize)]
struct FpcalcJson {
    duration: f64,        // <-- accept float or int
    fingerprint: String, // base64
}

/// Run the Chromaprint CLI (fpcalc) and parse its JSON output.
pub fn fingerprint_with_fpcalc(path: &Path) -> Result<Fingerprint> {
    // Read custom exe path if provided; otherwise rely on PATH ("fpcalc")
    let exe = std::env::var("FPCALC_PATH").unwrap_or_else(|_| "fpcalc".to_string());

    let output = Command::new(exe)
        .arg("-json")
        .arg(path)
        .output()
        .map_err(|e| eyre!("failed to run fpcalc: {e}. Set FPCALC_PATH or put fpcalc.exe on PATH"))?;

    if !output.status.success() {
        bail!(
            "fpcalc failed (code {:?}): {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let stdout = String::from_utf8(output.stdout)?;
    let parsed: FpcalcJson = serde_json::from_str(&stdout)
        .map_err(|e| eyre!("failed to parse fpcalc JSON: {e}\nstdout: {stdout}"))?;

    Ok(Fingerprint {
        duration_secs: parsed.duration.round() as u32, // round to nearest second
        fp_base64: parsed.fingerprint,
    })
}
