use riverline_solver::{
    locked_general::{run_locked, LockedInput},
    turn::query_turn,
};
use std::io::Read;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args().collect();
    if a.len() != 3 {
        return Err("usage: locked-general INPUT OUTPUT_PREFIX".into());
    }
    if std::path::Path::new(&format!("{}.bin", a[2])).exists()
        || std::path::Path::new(&format!("{}.json", a[2])).exists()
    {
        return Err("refusing to overwrite an existing solution".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&a[1])?
        .take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 1024 * 1024 {
        return Err("oversized input".into());
    }
    let input: LockedInput = serde_json::from_slice(&bytes)?;
    let (mut game, report) = run_locked(input, || false)?;
    let root = query_turn(&mut game, &[])?;
    postflop_solver::save_data_to_file(
        &game,
        &riverline_solver::locked_artifact::memo(&bytes, &report)?,
        format!("{}.bin", a[2]),
        None,
    )?;
    std::fs::write(
        format!("{}.json", a[2]),
        serde_json::to_vec(&serde_json::json!({"report":report,"root":root}))?,
    )?;
    Ok(())
}
