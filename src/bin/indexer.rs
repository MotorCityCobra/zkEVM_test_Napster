use std::{fs, path::PathBuf};
use clap::{ArgAction, Parser};
use dotenvy::dotenv;
use eyre::{eyre, Result};

use royalty_demo::audio::chromaprint_cli::fingerprint_with_fpcalc;
use royalty_demo::index::{resolve_index_path, Index, IndexEntry};

#[derive(Parser, Debug)]
#[command(name = "indexer", about = "Fingerprint audio (Chromaprint) and populate local index.json")]
struct Args {
    /// One or more audio files. If omitted, falls back to AUDIO_FILE or AUDIO_DIR in .env
    files: Vec<PathBuf>,  // <-- not required anymore

    /// Overrides; if omitted, falls back to .env
    #[arg(long)] addr: Option<String>,
    #[arg(long)] work_id: Option<String>,
    #[arg(long)] artist: Option<String>,
    #[arg(long)] chain_id: Option<u64>,
    #[arg(long)] index_path: Option<PathBuf>,
    #[arg(long)] note: Option<String>,

    /// Print what would be written but don't modify the index (or set INDEXER_PRINT_ONLY=true)
    #[arg(long, action = ArgAction::SetTrue)]
    dry_run: bool,
}

fn main() -> Result<()> {
    dotenv().ok();
    let args = Args::parse();

    // -------- collect files --------
    let mut files = args.files.clone();
    if files.is_empty() {
        if let Ok(one) = std::env::var("AUDIO_FILE") {
            files.push(PathBuf::from(one));
        } else if let Ok(dir) = std::env::var("AUDIO_DIR") {
            let exts = ["mp3","flac","m4a","wav","ogg","mp4","aac","mkv","webm","mpv"];
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let p = entry.path();
                if p.is_file() {
                    if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                        if exts.iter().any(|e| e.eq_ignore_ascii_case(ext)) {
                            files.push(p);
                        }
                    }
                }
            }
        }
    }
    if files.is_empty() {
        return Err(eyre!("No audio files. Provide files on the CLI, or set AUDIO_FILE or AUDIO_DIR in .env"));
    }

    // -------- resolve settings (flags override env) --------
    let index_path = args.index_path
        .or_else(|| std::env::var("INDEX_PATH").ok().map(PathBuf::from))
        .unwrap_or_else(resolve_index_path);

    let chain_id = args.chain_id
        .or_else(|| std::env::var("CHAIN_ID").ok().and_then(|s| s.parse().ok()))
        .unwrap_or(0);

    let addr = args.addr.or_else(|| std::env::var("CONTRACT_ADDR").ok());
    let work_id = args.work_id.or_else(|| std::env::var("WORK_ID").ok());
    let artist = args.artist
        .or_else(|| std::env::var("ARTIST_ADDRESS").ok())
        .unwrap_or_default();

    let dry_run = args.dry_run || std::env::var("INDEXER_PRINT_ONLY").ok().as_deref() == Some("true");
    let note_from_env = std::env::var("INDEX_NOTE").ok();

    // -------- load index --------
    let mut idx = Index::load_or_init(&index_path)?;
    let mut wrote = false;

    for file in files {
        let fp = fingerprint_with_fpcalc(&file)?;
        println!("✅ {}  duration={}s", file.display(), fp.duration_secs);
        println!("   fp(base64) head: {}...", &fp.fp_base64[..fp.fp_base64.len().min(64)]);

        if let Some(ref addr) = addr {
            let work_id = work_id.clone().ok_or_else(|| eyre!("WORK_ID is required (set in .env or pass --work-id)"))?;
            let entry = IndexEntry {
                chain_id,
                contract_addr: addr.clone(),
                work_id,
                artist_addr: artist.clone(),
                duration_secs: fp.duration_secs,
                note: args.note.clone().or(note_from_env.clone()).or_else(|| Some(file.display().to_string())),
            };
            if dry_run {
                println!("   [DRY RUN] would upsert into {} for this fingerprint:\n   {:?}", index_path.display(), entry);
            } else {
                idx.upsert(fp.fp_base64.clone(), entry);
                wrote = true;
                println!("   ✍️  wrote mapping for chain_id {} into {}", chain_id, index_path.display());
            }
        } else {
            println!("   (no CONTRACT_ADDR / --addr) Not writing to index. Print-only.");
        }
    }

    if wrote && !dry_run {
        idx.save(&index_path)?;
        println!("💾 Saved index → {}", index_path.display());
    }
    Ok(())
}
