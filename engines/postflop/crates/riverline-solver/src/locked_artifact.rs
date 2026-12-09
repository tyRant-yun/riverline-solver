//! Explicit experimental-artifact boundary, separate from every legacy loader.
use crate::locked_general::{LockedInput, MultiStreetLock};
use crate::Report;
use postflop_solver::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
};
pub const FORMAT: &str = "riverline-locked-general-experimental/2";
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Quality {
    pub scope: String,
    pub exploitability: f32,
    pub stop_reason: String,
    pub iterations: u32,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Metadata {
    format: String,
    input_sha256: String,
    input_json: String,
    quality: Quality,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenLockedQuery {
    pub native_sha256: String,
    pub input_sha256: String,
    pub max_memory_bytes: u64,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockedSource {
    pub format: String,
    pub base_schema_version: u32,
    pub constraints: Vec<MultiStreetLock>,
    pub quality: Quality,
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn memo(input_bytes: &[u8], report: &Report<LockedInput>) -> Result<String, String> {
    if input_bytes.len() > 1024 * 1024 {
        return Err("unsupported-input: locked input exceeds 1MiB".into());
    }
    let input: LockedInput = serde_json::from_slice(input_bytes).map_err(|e| e.to_string())?;
    if serde_json::to_value(&input).map_err(|e| e.to_string())?
        != serde_json::to_value(&report.input).map_err(|e| e.to_string())?
    {
        return Err("artifact-error: report/input mismatch".into());
    }
    let metadata = Metadata {
        format: FORMAT.into(),
        input_sha256: sha(input_bytes),
        input_json: String::from_utf8(input_bytes.to_vec()).map_err(|e| e.to_string())?,
        quality: Quality {
            scope: report.quality_scope.clone(),
            exploitability: report.exploitability,
            stop_reason: report.stop_reason.clone(),
            iterations: report.iterations,
        },
    };
    Ok(format!(
        "{FORMAT}:{}",
        serde_json::to_string(&metadata).map_err(|e| e.to_string())?
    ))
}
pub fn load(
    path: &Path,
    request: &OpenLockedQuery,
) -> Result<(PostFlopGame, LockedSource), String> {
    let hash = |s: &str| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    };
    if !hash(&request.native_sha256)
        || !hash(&request.input_sha256)
        || request.max_memory_bytes == 0
        || request.max_memory_bytes > 4 * 1024 * 1024 * 1024
    {
        return Err("unsupported-input: experimental query identity/budget".into());
    }
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.file_type().is_file() || meta.len() > 4 * 1024 * 1024 * 1024 {
        return Err("artifact-error: experimental file bounds".into());
    }
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    if format!("{:x}", hasher.finalize()) != request.native_sha256 {
        return Err("artifact-error: native checksum mismatch".into());
    }
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let (mut game, memo): (PostFlopGame, String) =
        load_data_from_std_read(&mut BufReader::new(file), Some(request.max_memory_bytes))?;
    let payload = memo
        .strip_prefix(&format!("{FORMAT}:"))
        .ok_or("artifact-error: explicit experimental format /2 required")?;
    if payload.len() > 2 * 1024 * 1024 {
        return Err("artifact-error: metadata bounds".into());
    }
    let metadata: Metadata = serde_json::from_str(payload)
        .map_err(|e| format!("artifact-error: experimental metadata {e}"))?;
    if metadata.format != FORMAT
        || metadata.input_sha256 != request.input_sha256
        || sha(metadata.input_json.as_bytes()) != request.input_sha256
        || metadata.input_json.len() > 1024 * 1024
    {
        return Err("artifact-error: experimental embedded input mismatch".into());
    }
    let input: LockedInput =
        serde_json::from_str(&metadata.input_json).map_err(|e| e.to_string())?;
    if input.protocol_version != "riverline-locked-general-experimental/1"
        || ![8, 9].contains(&input.base.schema_version)
        || !input.base.locks.is_empty()
        || input.constraints.is_empty()
        || input.constraints.len() > 128
        || metadata.quality.scope != "constrained-game-upstream-half-nashconv"
        || !metadata.quality.exploitability.is_finite()
        || !["quality-target", "iteration-limit"].contains(&metadata.quality.stop_reason.as_str())
        || metadata.quality.iterations > input.base.limits.max_iterations
        || (metadata.quality.stop_reason == "quality-target"
            && metadata.quality.exploitability > input.base.limits.target_exploitability)
    {
        return Err("artifact-error: experimental model/quality metadata".into());
    }
    let compressed = input.base.schema_version == 9;
    let bytes = if compressed {
        game.memory_usage().1
    } else {
        game.memory_usage().0
    };
    game.back_to_root();
    if game.is_memory_allocated() != Some(compressed)
        || bytes > request.max_memory_bytes
        || bytes > input.base.limits.max_memory_bytes
        || game.current_board().len() != input.base.board.len()
        || [0, 1].iter().any(|&p| game.private_cards(p).len() > 1176)
    {
        return Err("artifact-error: experimental storage/budget/board".into());
    }
    Ok((
        game,
        LockedSource {
            format: FORMAT.into(),
            base_schema_version: input.base.schema_version,
            constraints: input.constraints,
            quality: metadata.quality,
        },
    ))
}
