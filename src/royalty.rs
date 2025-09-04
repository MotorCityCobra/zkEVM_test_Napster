use eyre::{bail, eyre, Result};
use ethers::{
    abi::Abi,
    contract::{Contract, ContractFactory},
    middleware::SignerMiddleware,
    providers::{Middleware, Provider, Http},
    signers::LocalWallet,
    types::{Address, Bytes, TransactionRequest, U256},
};
use std::sync::Arc;

/// Ensure we have a SongRoyalty contract for `work_id` (reuse if provided), then send `value_wei`.
/// Returns the address used (existing or newly deployed).
pub async fn ensure_contract_and_pay(
    client: Arc<SignerMiddleware<Provider<Http>, LocalWallet>>,
    abi: &Abi,
    bytecode: &Bytes,
    work_id: &str,
    artist: Address,
    value_wei: U256,
    existing_addr: Option<&str>, // Some("0x...") to reuse; None to deploy
) -> Result<Address> {
    // ---- choose or deploy ----
    let addr = if let Some(addr_str) = existing_addr {
        let addr = addr_str.parse::<Address>()?;
        eprintln!("[ensure] using existing address: {addr:?}");

        // (1) sanity: does code exist at this address?
        let code = client.get_code(addr, None).await?;
        if code.0.is_empty() {
            bail!("No bytecode at {addr:?}. That address is not a contract on this RPC/chain.");
        }

        // (2) sanity: does our ABI even have workId()?
        if !abi.functions().any(|f| f.name == "workId") {
            bail!("ABI does not contain function `workId()`. Make sure you're loading the SongRoyalty ABI.");
        }

        // (3) sanity: read on-chain workId for safety
        let existing = Contract::new(addr, abi.clone(), client.clone());
        let onchain_work_id = existing
            .method::<_, String>("workId", ())
            .map_err(|e| eyre!("ABI/func mismatch constructing `workId()` call: {e}"))?
            .call()
            .await
            .map_err(|e| eyre!("`workId()` call failed at {addr:?}. \
                Likely wrong ABI or this address is not a SongRoyalty contract. Underlying: {e}"))?;

        if onchain_work_id != work_id {
            bail!(
                "WORK_ID mismatch at {addr:?}. .env/index has '{}', on-chain has '{}'. Refusing to pay.",
                work_id, onchain_work_id
            );
        }
        addr
    } else {
        // deploy new
        eprintln!("[ensure] deploying new SongRoyalty for work_id='{work_id}', artist={artist:?}");
        let factory = ContractFactory::new(abi.clone(), bytecode.clone(), client.clone());
        let deployed = factory
            .deploy((work_id.to_owned(), artist))?
            .send()
            .await?;
        let new_addr = deployed.address();
        eprintln!("[ensure] deployed at {new_addr:?}");
        new_addr
    };

    // ---- send payment ----
    let tx = TransactionRequest::new().to(addr).value(value_wei);
    let pending = client
        .send_transaction(tx, None)
        .await
        .map_err(|e| eyre!("Failed to send tx to {addr:?}: {e}"))?;
    let receipt = pending
        .await
        .map_err(|e| eyre!("Tx dropped while awaiting receipt: {e}"))?;
    if let Some(r) = &receipt {
        eprintln!("[ensure] payment tx hash: {:?}", r.transaction_hash);
    } else {
        eprintln!("[ensure] warning: no receipt yet (provider returned None)");
    }

    Ok(addr)
}
