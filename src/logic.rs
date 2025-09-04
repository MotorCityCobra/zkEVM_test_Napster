// use dotenvy::dotenv;
// use eyre::{bail, Result};
// use ethers::{
//     abi::Abi,
//     middleware::SignerMiddleware,
//     providers::{Http, Provider, Middleware},
//     signers::{LocalWallet, Signer},
//     types::{Address, Bytes, U256},
//     utils::parse_ether,
// };
// use hex::decode as hex_decode;
// use serde_json::from_str as json_from_str;
// use std::{env, fs, path::PathBuf, sync::Arc};

// use crate::audio;
// use crate::index;
// use crate::royalty::ensure_contract_and_pay;


// pub async fn run() -> Result<()> {
//     dotenv().ok();

//     // ---------- env ----------
//     let rpc = env::var("ZKEVM_RPC")?;
//     let chain_id: u64 = env::var("CHAIN_ID")?.parse()?;
//     let pk = {
//         let mut v = env::var("PRIVATE_KEY")?;
//         if !v.starts_with("0x") { v = format!("0x{v}"); }
//         v
//     };
//     let work_id = env::var("WORK_ID")?;
//     let artist: Address = env::var("ARTIST_ADDRESS")?.parse()?;
//     let amount_eth = env::var("PAY_AMOUNT").unwrap_or_else(|_| "0.001".into());
//     let value_wei: U256 = parse_ether(amount_eth.as_str())?;

//     // ---------- client ----------
//     // if you don't need `rpc` later, you can pass it by value (no clone)
//     let provider = Provider::<Http>::try_from(rpc)?;
//     let wallet = pk.parse::<LocalWallet>()?.with_chain_id(chain_id);
//     let client = Arc::new(SignerMiddleware::new(provider, wallet));

//     // sanity: chain + balance
//     let onchain_id = client.provider().get_chainid().await?;
//     if onchain_id != chain_id.into() {
//         bail!("RPC chain mismatch: wanted {}, got {}", chain_id, onchain_id);
//     }
//     let me = client.signer().address();
//     let bal = client.get_balance(me, None).await?;
//     if bal.is_zero() {
//         bail!("Your EVM balance is 0 wei for {:?}. Fund it and retry.", me);
//     }

//     // ---------- artifacts ----------
//     let (abi, bytecode) = load_artifacts()?;

//     // ---------- fingerprint ---------- (REQUIRED for local index)
//     let audio_path_str = env::var("AUDIO_FILE")
//         .map_err(|_| eyre::eyre!("AUDIO_FILE is required for local fingerprint index"))?;
//     let audio_path = PathBuf::from(&audio_path_str);
//     let fp = audio::chromaprint_cli::fingerprint_with_fpcalc(&audio_path)?;
//     println!("Chromaprint duration={}s", fp.duration_secs);
//     println!("Fingerprint (base64) head: {}...", &fp.fp_base64[..fp.fp_base64.len().min(64)]);

//     // ---------- index load & lookup ----------
//     let index_path = index::resolve_index_path();
//     // let mut idx = index::Index::load(&index_path)?;
//     let mut idx = index::Index::load_or_init(&index_path)?;

//     let from_index = idx.get(&fp.fp_base64, chain_id).map(|e| e.contract_addr.as_str());

//     if let Some(addr) = from_index {
//         println!("Found local index match for this fingerprint on chain {}: {}", chain_id, addr);
//     } else {
//         println!("No local index match for this fingerprint on chain {}. Will deploy & index.", chain_id);
//     }

//     // ---------- core flow (index first; env CONTRACT_ADDR fallback) ----------
//     let env_existing = std::env::var("CONTRACT_ADDR").ok();
//     // prefer index; else env; else none
//     let selected_existing = from_index.or(env_existing.as_deref());

//     let used_addr = ensure_contract_and_pay(
//         client.clone(),
//         &abi,
//         &bytecode,
//         &work_id,
//         artist,
//         value_wei,
//         selected_existing,
//     ).await?;

//     // ---------- if it was not in the index, store it ----------
//     if from_index.is_none() {
//         let entry = index::IndexEntry {
//             chain_id,
//             contract_addr: format!("{used_addr:?}").trim_matches('"').to_string(), // pretty to 0x..
//             work_id: work_id.clone(),
//             artist_addr: format!("{artist:?}").trim_matches('"').to_string(),
//             duration_secs: fp.duration_secs,
//             note: None,
//         };
//         idx.upsert(fp.fp_base64.clone(), entry);
//         idx.save(&index_path)?;
//         println!("Indexed: fingerprint → {used_addr:?} at {}", index_path.display());
//     }

//     println!("Done. Contract used: {:?}", used_addr);
//     Ok(())
// }

// fn load_artifacts() -> Result<(Abi, Bytes)> {
//     let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
//     let abi_path = root.join("build").join("royalty_sol_SongRoyalty.abi");
//     let bin_path = root.join("build").join("royalty_sol_SongRoyalty.bin");

//     let abi_json = fs::read_to_string(&abi_path)?;
//     let bin_hex  = fs::read_to_string(&bin_path)?;
//     let abi: Abi = json_from_str(&abi_json)?;

//     let bin_clean: String = bin_hex.split_whitespace().collect();
//     if bin_clean.is_empty() { bail!("BIN file is empty: {}", bin_path.display()); }
//     if bin_clean.len() % 2 != 0 { bail!("BIN hex has odd length ({}).", bin_clean.len()); }
//     let bytecode = Bytes::from(hex_decode(&bin_clean)?);

//     Ok((abi, bytecode))
// }

