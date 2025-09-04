// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;
use sha2::{Sha256, Digest};
use std::env;
use std::io::Write;
use tempfile::NamedTempFile;

// Import your existing royalty system
use royalty_demo::{
    audio::chromaprint_cli::fingerprint_with_fpcalc,
    index::{Index, IndexEntry, resolve_index_path},
    royalty::ensure_contract_and_pay,
};

use ethers::{
    abi::Abi,
    middleware::SignerMiddleware,
    providers::{Http, Provider, Middleware},
    signers::{LocalWallet, Signer},
    types::{Address, Bytes, U256},
    utils::parse_ether,
};

#[derive(Debug, Serialize, Deserialize)]
pub struct UploadRequest {
    audio_file_content: String, // Base64 encoded audio file content
    audio_file_name: String,     // Original filename
    pay_amount: String,
    private_key: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UploadResponse {
    success: bool,
    contract_address: Option<String>,
    message: String,
    fingerprint: Option<String>,
    work_id: Option<String>,
}

// Global state for the blockchain client
struct AppState {
    client: Option<Arc<SignerMiddleware<Provider<Http>, LocalWallet>>>,
    abi: Option<Abi>,
    bytecode: Option<Bytes>,
}

// Generate WORK_ID from fingerprint hash
fn generate_work_id(fingerprint: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(fingerprint.as_bytes());
    let result = hasher.finalize();
    format!("KASPA:{}", hex::encode(&result[..8])) // Use first 8 bytes for shorter ID
}

#[tauri::command]
async fn upload_audio(
    request: UploadRequest,
    state: tauri::State<'_, Arc<Mutex<AppState>>>,
) -> Result<UploadResponse, String> {
    let mut state_guard = state.lock().await;
    
    // Set FPCALC_PATH to the bundled executable
    let exe_path = std::env::current_exe()
        .map_err(|e| format!("Failed to get executable path: {}", e))?;
    let exe_dir = exe_path.parent()
        .ok_or("Failed to get executable directory")?;
    
    // Try multiple possible locations for fpcalc.exe
    let exe_dir_fpcalc = exe_dir.join("fpcalc.exe");
    let resources_fpcalc = exe_dir.join("resources").join("fpcalc.exe");
    let vendor_fpcalc = exe_dir.join("vendor").join("windows").join("fpcalc.exe");
    
    println!("DEBUG: Checking exe_dir: {:?}", exe_dir);
    println!("DEBUG: Checking exe_dir/fpcalc.exe: {:?} (exists: {})", exe_dir_fpcalc, exe_dir_fpcalc.exists());
    println!("DEBUG: Checking resources/fpcalc.exe: {:?} (exists: {})", resources_fpcalc, resources_fpcalc.exists());
    println!("DEBUG: Checking vendor/windows/fpcalc.exe: {:?} (exists: {})", vendor_fpcalc, vendor_fpcalc.exists());
    
    let fpcalc_path = if exe_dir_fpcalc.exists() {
        println!("DEBUG: Using exe_dir/fpcalc.exe");
        exe_dir_fpcalc
    } else if resources_fpcalc.exists() {
        println!("DEBUG: Using resources/fpcalc.exe");
        resources_fpcalc
    } else if vendor_fpcalc.exists() {
        println!("DEBUG: Using vendor/windows/fpcalc.exe");
        vendor_fpcalc
    } else {
        println!("DEBUG: Falling back to PATH");
        std::path::PathBuf::from("fpcalc")
    };
    
    // Debug: Log what path we're setting
    println!("DEBUG: Setting FPCALC_PATH to: {:?}", fpcalc_path);
    println!("DEBUG: File exists: {}", fpcalc_path.exists());
    if fpcalc_path.exists() {
        println!("DEBUG: File is file: {}", fpcalc_path.is_file());
    }
    
    std::env::set_var("FPCALC_PATH", fpcalc_path);
    
    // Load artifacts if not already loaded
    if state_guard.abi.is_none() || state_guard.bytecode.is_none() {
        let (abi, bytecode) = load_artifacts().map_err(|e| e.to_string())?;
        state_guard.abi = Some(abi);
        state_guard.bytecode = Some(bytecode);
    }
    
    // Get values from .env file
    let rpc = env::var("ZKEVM_RPC")
        .map_err(|_| "ZKEVM_RPC not set in .env file")?;
    let chain_id: u64 = env::var("CHAIN_ID")
        .map_err(|_| "CHAIN_ID not set in .env file")?
        .parse()
        .map_err(|_| "CHAIN_ID must be a number")?;
    let artist: Address = env::var("ARTIST_ADDRESS")
        .map_err(|_| "ARTIST_ADDRESS not set in .env file")?
        .parse()
        .map_err(|_| "Invalid ARTIST_ADDRESS format")?;
    
    // Create blockchain client
    let provider = Provider::<Http>::try_from(&rpc)
        .map_err(|e| format!("Failed to create provider: {}", e))?;
    
    let mut pk = request.private_key.clone();
    if !pk.starts_with("0x") {
        pk = format!("0x{}", pk);
    }
    
    let wallet = pk.parse::<LocalWallet>()
        .map_err(|e| format!("Failed to parse private key: {}", e))?
        .with_chain_id(chain_id);
    
    let client = Arc::new(SignerMiddleware::new(provider, wallet));
    
    // Verify chain ID
    let onchain_id = client.provider().get_chainid().await
        .map_err(|e| format!("Failed to get chain ID: {}", e))?;
    if onchain_id != chain_id.into() {
        return Err(format!("RPC chain mismatch: wanted {}, got {}", chain_id, onchain_id));
    }
    
    // Check balance
    let me = client.signer().address();
    let bal = client.get_balance(me, None).await
        .map_err(|e| format!("Failed to get balance: {}", e))?;
    if bal.is_zero() {
        return Err(format!("Your EVM balance is 0 for {:?}. Fund it and retry.", me));
    }
    
    // Decode base64 audio content and create temporary file
    let audio_bytes = base64::decode(&request.audio_file_content)
        .map_err(|e| format!("Failed to decode audio file: {}", e))?;
    
    let mut temp_file = NamedTempFile::new()
        .map_err(|e| format!("Failed to create temporary file: {}", e))?;
    temp_file.write_all(&audio_bytes)
        .map_err(|e| format!("Failed to write audio file: {}", e))?;
    
    // Generate fingerprint from temporary file
    let audio_path = temp_file.path().to_path_buf();
    let fp = fingerprint_with_fpcalc(&audio_path)
        .map_err(|e| format!("Failed to generate fingerprint: {}", e))?;
    
    // Generate WORK_ID from fingerprint hash
    let work_id = generate_work_id(&fp.fp_base64);
    
    // Load index and lookup
    let index_path = resolve_index_path();
    let mut idx = Index::load_or_init(&index_path)
        .map_err(|e| format!("Failed to load index: {}", e))?;
    
    let from_index = idx.get(&fp.fp_base64, chain_id)
        .map(|e| e.contract_addr.as_str());
    
    let value_wei: U256 = parse_ether(&request.pay_amount)
        .map_err(|e| format!("Failed to parse pay amount: {}", e))?;
    
    // Ensure contract and pay
    let used_addr = ensure_contract_and_pay(
        client.clone(),
        state_guard.abi.as_ref().unwrap(),
        state_guard.bytecode.as_ref().unwrap(),
        &work_id,
        artist,
        value_wei,
        from_index,
    ).await.map_err(|e| format!("Failed to ensure contract and pay: {}", e))?;
    
    // Update index if new
    if from_index.is_none() {
        let entry = IndexEntry {
            chain_id: chain_id,
            contract_addr: format!("{:?}", used_addr).trim_matches('"').to_string(),
            work_id: work_id.clone(),
            artist_addr: format!("{:?}", artist).trim_matches('"').to_string(),
            duration_secs: fp.duration_secs,
            note: Some(request.audio_file_name),
        };
        idx.upsert(fp.fp_base64.clone(), entry);
        idx.save(&index_path)
            .map_err(|e| format!("Failed to save index: {}", e))?;
    }
    
    // Clean up temporary file
    temp_file.close()
        .map_err(|e| format!("Failed to close temporary file: {}", e))?;
    
    Ok(UploadResponse {
        success: true,
        contract_address: Some(format!("{:?}", used_addr)),
        message: "Upload successful!".to_string(),
        fingerprint: Some(fp.fp_base64),
        work_id: Some(work_id),
    })
}

#[tauri::command]
async fn get_fingerprint(audio_file_path: String) -> Result<String, String> {
    // Set FPCALC_PATH to the bundled executable
    let exe_path = std::env::current_exe()
        .map_err(|e| format!("Failed to get executable path: {}", e))?;
    let exe_dir = exe_path.parent()
        .ok_or("Failed to get executable directory")?;
    
    // Try multiple possible locations for fpcalc.exe
    let exe_dir_fpcalc = exe_dir.join("fpcalc.exe");
    let resources_fpcalc = exe_dir.join("resources").join("fpcalc.exe");
    let vendor_fpcalc = exe_dir.join("vendor").join("windows").join("fpcalc.exe");
    
    println!("DEBUG: Checking exe_dir: {:?}", exe_dir);
    println!("DEBUG: Checking exe_dir/fpcalc.exe: {:?} (exists: {})", exe_dir_fpcalc, exe_dir_fpcalc.exists());
    println!("DEBUG: Checking resources/fpcalc.exe: {:?} (exists: {})", resources_fpcalc, resources_fpcalc.exists());
    println!("DEBUG: Checking vendor/windows/fpcalc.exe: {:?} (exists: {})", vendor_fpcalc, vendor_fpcalc.exists());
    
    let fpcalc_path = if exe_dir_fpcalc.exists() {
        println!("DEBUG: Using exe_dir/fpcalc.exe");
        exe_dir_fpcalc
    } else if resources_fpcalc.exists() {
        println!("DEBUG: Using resources/fpcalc.exe");
        resources_fpcalc
    } else if vendor_fpcalc.exists() {
        println!("DEBUG: Using vendor/windows/fpcalc.exe");
        vendor_fpcalc
    } else {
        println!("DEBUG: Falling back to PATH");
        std::path::PathBuf::from("fpcalc")
    };
    
    // Debug: Log what path we're setting
    println!("DEBUG: Setting FPCALC_PATH to: {:?}", fpcalc_path);
    println!("DEBUG: File exists: {}", fpcalc_path.exists());
    if fpcalc_path.exists() {
        println!("DEBUG: File is file: {}", fpcalc_path.is_file());
    }
    
    std::env::set_var("FPCALC_PATH", fpcalc_path);
    
    let audio_path = std::path::PathBuf::from(audio_file_path);
    let fp = fingerprint_with_fpcalc(&audio_path)
        .map_err(|e| format!("Failed to generate fingerprint: {}", e))?;
    
    Ok(fp.fp_base64)
}

fn load_artifacts() -> Result<(Abi, Bytes), Box<dyn std::error::Error>> {
    use hex::decode as hex_decode;
    use serde_json::from_str as json_from_str;
    
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let abi_path = root.join("build").join("royalty_sol_SongRoyalty.abi");
    let bin_path = root.join("build").join("royalty_sol_SongRoyalty.bin");
    
    let abi_json = std::fs::read_to_string(&abi_path)?;
    let bin_hex = std::fs::read_to_string(&bin_path)?;
    let abi: Abi = json_from_str(&abi_json)?;
    
    let bin_clean: String = bin_hex.split_whitespace().collect();
    if bin_clean.is_empty() {
        return Err("BIN file is empty".into());
    }
    if bin_clean.len() % 2 != 0 {
        return Err("BIN hex has odd length".into());
    }
    let bytecode = Bytes::from(hex_decode(&bin_clean)?);
    
    Ok((abi, bytecode))
}

fn main() {
    // Load .env file at startup
    dotenvy::dotenv().ok();
    
    let app_state = Arc::new(Mutex::new(AppState {
        client: None,
        abi: None,
        bytecode: None,
    }));
    
    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            upload_audio,
            get_fingerprint
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
