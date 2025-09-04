// src/bin/upload.rs
use clap::Parser;
use dotenvy::dotenv;
use eyre::{bail, eyre, Result};
use std::{env, fs, path::PathBuf, sync::Arc};

use ethers::{
    abi::Abi,
    middleware::SignerMiddleware,
    providers::{Http, Provider, Middleware}, // <- bring Middleware trait into scope
    signers::{LocalWallet, Signer},
    types::{Address, Bytes, U256},
    utils::parse_ether,
};

use royalty_demo::audio::chromaprint_cli::fingerprint_with_fpcalc;
use royalty_demo::index::{Index, IndexEntry, resolve_index_path};
use royalty_demo::royalty::ensure_contract_and_pay;

#[derive(Parser, Debug)]
#[command(name = "upload", about = "Fingerprint, look up contract or deploy, then pay")]
struct Args {
    /// Audio file to process (optional; falls back to AUDIO_FILE in .env)
    file: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenv().ok();

    // ---------- inputs ----------
    let file = if let Some(f) = Args::parse().file {
        f
    } else {
        PathBuf::from(env::var("AUDIO_FILE")
            .map_err(|_| eyre!("AUDIO_FILE not set and no file arg provided"))?)
    };
    if !file.exists() {
        bail!("Input file does not exist: {}", file.display());
    }

    let rpc = env::var("ZKEVM_RPC")?;
    let chain_id: u64 = env::var("CHAIN_ID")?.parse()?;
    let mut pk = env::var("PRIVATE_KEY")?;
    if !pk.starts_with("0x") { pk = format!("0x{pk}"); }

    let work_id = env::var("WORK_ID")?;
    let artist: Address = env::var("ARTIST_ADDRESS")?.parse()?;
    let pay_amount_eth = env::var("PAY_AMOUNT").unwrap_or_else(|_| "0.001".into());
    let value_wei: U256 = parse_ether(pay_amount_eth.as_str())?;

    // ---------- client ----------
    let provider = Provider::<Http>::try_from(rpc)?;
    let wallet = pk.parse::<LocalWallet>()?.with_chain_id(chain_id);
    let client = Arc::new(SignerMiddleware::new(provider, wallet));

    // sanity: same chain + some balance
    let onchain = client.provider().get_chainid().await?;
    if onchain != chain_id.into() {
        bail!("RPC chain mismatch: wanted {}, got {}", chain_id, onchain);
    }
    let me = client.signer().address();
    let bal = client.get_balance(me, None).await?;
    if bal.is_zero() {
        bail!("Your EVM balance is 0 for {:?}. Fund it and retry.", me);
    }

    // ---------- artifacts ----------
    let (abi, bytecode) = load_artifacts()?;

    // ---------- fingerprint ----------
    let fp = fingerprint_with_fpcalc(&file)?;
    eprintln!("fingerprint len={}  duration={}s", fp.fp_base64.len(), fp.duration_secs);

    // ---------- index lookup ----------
    let index_path = resolve_index_path();
    let mut idx = Index::load_or_init(&index_path)?;
    let from_index = idx.get(&fp.fp_base64, chain_id).map(|e| e.contract_addr.as_str());

    // prefer local index; else .env; else deploy
    let   = env::var("CONTRACT_ADDR").ok();
    let selected_existing = from_index.or(env_existing.as_deref());

    // ---------- ensure contract & pay ----------
    let used_addr = ensure_contract_and_pay(
        client.clone(),
        &abi,
        &bytecode,
        &work_id,
        artist,
        value_wei,
        selected_existing, // Some("0x...") to use existing; None to deploy new
    ).await?;

    // ---------- write index if new ----------
    if from_index.is_none() {
        let entry = IndexEntry {
            chain_id,
            contract_addr: format!("{used_addr:?}").trim_matches('"').to_string(),
            work_id: work_id.clone(),
            artist_addr: format!("{artist:?}").trim_matches('"').to_string(),
            duration_secs: fp.duration_secs,
            note: Some(file.display().to_string()),
        };
        idx.upsert(fp.fp_base64.clone(), entry);
        idx.save(&index_path)?;
        eprintln!("Indexed fingerprint → {used_addr:?} on chain {} at {}", chain_id, index_path.display());
    }

    println!("Done. Contract used: {:?}", used_addr);
    Ok(())
}

fn load_artifacts() -> Result<(Abi, Bytes)> {
    use hex::decode as hex_decode;
    use serde_json::from_str as json_from_str;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let abi_path = root.join("build").join("royalty_sol_SongRoyalty.abi");
    let bin_path = root.join("build").join("royalty_sol_SongRoyalty.bin");

    let abi_json = fs::read_to_string(&abi_path)?;
    let bin_hex  = fs::read_to_string(&bin_path)?;
    let abi: Abi = json_from_str(&abi_json)?;

    let bin_clean: String = bin_hex.split_whitespace().collect();
    if bin_clean.is_empty() { bail!("BIN file is empty: {}", bin_path.display()); }
    if bin_clean.len() % 2 != 0 { bail!("BIN hex has odd length ({}).", bin_clean.len()); }
    let bytecode = Bytes::from(hex_decode(&bin_clean)?);

    Ok((abi, bytecode))
}
