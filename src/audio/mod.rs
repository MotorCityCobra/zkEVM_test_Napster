pub mod chromaprint_cli;

// Common type returned by both implementations.
#[derive(Debug, Clone)]
pub struct Fingerprint {
    pub duration_secs: u32,
    /// Base64-encoded Chromaprint fingerprint, the format AcoustID expects.
    pub fp_base64: String,
}
