use std::{collections::{HashMap, HashSet}, fs, path::Path, sync::Arc};
use dotenvy::dotenv;
use eyre::{eyre, Result};
use serde::Deserialize;
use ethers::{
    abi::Abi,
    contract::Contract,
    providers::{Http, Middleware, Provider},
    types::{Address, Filter, H256, U256, BlockNumber},
    utils::keccak256,
};

// EVM_RPC = "https://<your-kasplex-or-igra-evm-rpc>"
// $env:CHAIN_ID
// INDEX_PATH
// env::var("INDEX_PATH")

#[derive(Debug, Deserialize)]
struct IndexEntry {
    chain_id: u64,
    contract_addr: String,
    work_id: String,
    artist_addr: String,
    duration_secs: Option<u32>,
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
struct IndexFile {
    by_fingerprint: HashMap<String, Vec<IndexEntry>>,
}

fn load_index(path: &Path) -> Result<IndexFile> {
    let s = fs::read_to_string(path)?;
    Ok(serde_json::from_str::<IndexFile>(&s)?)
}

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install().ok();
    
    // Load .env file
    dotenv().ok();

    // ---- config ----
    // Point this at your Kasplex/IGRA RPC (HTTP is fine)
    let rpc = std::env::var("ZKEVM_RPC")
        .or_else(|_| std::env::var("EVM_RPC"))
        .map_err(|_| eyre!("Set ZKEVM_RPC (or EVM_RPC) to your L2 RPC URL"))?;
    let want_chain: Option<u64> = std::env::var("CHAIN_ID").ok().and_then(|s| s.parse().ok());

    // Path to your JSON index (the one you pasted)
    let index_path = if let Ok(path) = std::env::var("INDEX_PATH") {
        // Fix Unix-style absolute paths that don't work on Windows
        if path.starts_with("/") {
            println!("DEBUG: Detected Unix-style path: {}", path);
            let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let fixed_path = root.join(&path[1..]); // Remove leading slash
            println!("DEBUG: Fixed to Windows path: {:?}", fixed_path);
            fixed_path
        } else {
            std::path::PathBuf::from(path)
        }
    } else {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        println!("DEBUG: CARGO_MANIFEST_DIR = {:?}", env!("CARGO_MANIFEST_DIR"));
        println!("DEBUG: root = {:?}", root);
        let data_path = root.join("data");
        println!("DEBUG: data_path = {:?}", data_path);
        let final_path = data_path.join("index.json");
        println!("DEBUG: final_path = {:?}", final_path);
        final_path
    };
    
    println!("DEBUG: Using index path: {:?}", index_path);
    println!("DEBUG: Index file exists: {}", index_path.exists());

    // ---- connect ----
    let provider = Arc::new(Provider::<Http>::try_from(rpc)?);
    let latest = provider.get_block_number().await.unwrap_or_default();

    // Load ABI from the built contract
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let abi_path = root.join("build").join("royalty_sol_SongRoyalty.abi");
    println!("DEBUG: Using ABI path: {:?}", abi_path);
    println!("DEBUG: ABI file exists: {}", abi_path.exists());
    let abi_json = fs::read_to_string(&abi_path)?;
    let abi: Abi = serde_json::from_str(&abi_json)?;

    // ---- load addresses from index ----
    let idx = load_index(&index_path)?;
    let mut seen = HashSet::<(u64, String)>::new();
    let mut addrs = Vec::<(u64, Address)>::new();

    for (_fp, entries) in idx.by_fingerprint.iter() {
        for e in entries {
            if let Some(wc) = want_chain {
                if e.chain_id != wc { continue; }
            }
            let key = (e.chain_id, e.contract_addr.to_lowercase());
            if seen.insert(key) {
                if let Ok(addr) = e.contract_addr.parse::<Address>() {
                    addrs.push((e.chain_id, addr));
                }
            }
        }
    }

    if addrs.is_empty() {
        println!("No addresses found (check INDEX_PATH / CHAIN_ID).");
        return Ok(());
    }

    println!("Inspecting {} contract(s)... latest block = {}", addrs.len(), latest);

    // Event signature for PaymentReceived(address,uint256)
    let topic0 = H256::from_slice(&keccak256(b"PaymentReceived(address,uint256)"));

    for (chain_id, addr) in addrs {
        println!("\n=== {addr:?} (chain {chain_id}) ===");

        // 1) Is there code at the address?
        let code = provider.get_code(addr, None).await?;
        if code.0.is_empty() {
            println!("  ! No bytecode at this address (not a contract on this RPC).");
            continue;
        }

        // 2) Try reading workId() / artist()
        let contract = Contract::new(addr, abi.clone(), provider.clone());

        match contract.method::<_, String>("workId", ()) {
            Ok(m) => match m.call().await {
                Ok(wid) => println!("  workId : {}", wid),
                Err(e) => println!("  workId : <call failed>  ({e})"),
            },
            Err(e) => println!("  workId : <abi mismatch>  ({e})"),
        }

        match contract.method::<_, Address>("artist", ()) {
            Ok(m) => match m.call().await {
                Ok(artist) => println!("  artist : {:?}", artist),
                Err(e) => println!("  artist : <call failed>  ({e})"),
            },
            Err(e) => println!("  artist : <abi mismatch>  ({e})"),
        }

        // 3) Contract ETH balance (wei)
        let bal: U256 = provider.get_balance(addr, None).await?;
        println!("  balance: {} wei", bal);

        // 4) Recent PaymentReceived logs (last ~100k blocks; adjust as needed)
        let from_block = latest.saturating_sub(100_000u64.into());
        let filter = Filter::new()
            .address(addr)
            .from_block(BlockNumber::Number(from_block))
            .to_block(BlockNumber::Latest)
            .topic0(topic0);

        match provider.get_logs(&filter).await {
            Ok(logs) => {
                if logs.is_empty() {
                    println!("  events : (no PaymentReceived logs in last 100k blocks)");
                } else {
                    println!("  events : {} PaymentReceived", logs.len());
                }
            }
            Err(e) => println!("  events : <get_logs failed> ({e})"),
        }
    }

    Ok(())
}
