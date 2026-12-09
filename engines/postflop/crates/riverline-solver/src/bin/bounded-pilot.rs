use riverline_solver::{
    bounded_tree::{solve_river, TreeMenus},
    RiverInput,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io::Write;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args()
        .nth(1)
        .ok_or("usage: bounded-pilot NEW_OUTPUT_JSON")?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    let input: RiverInput = serde_json::from_value(
        json!({"schemaVersion":1,"caseId":"bounded-river-small-exact","board":["2c","7d","Jh","9s","3h"],"pot":200,"stack":2000,"ranges":[{"AcAd":1.0,"5c4c":0.6},{"KhKd":1.0,"8c8d":0.5}],"sizes":[["",""],["",""]],"limits":{"maxMemoryBytes":268435456,"maxSeconds":10,"maxIterations":3000,"targetExploitability":0.01},"locks":[]}),
    )?;
    let full = TreeMenus {
        bets: [
            vec![0.2, 0.33, 0.5, 0.75, 1.0, 1.2],
            vec![0.2, 0.33, 0.5, 0.75, 1.0, 1.2],
        ],
        three_bets: [vec![0.5, 1.0], vec![0.5, 1.0]],
    };
    let start = std::time::Instant::now();
    let baseline = solve_river(input.clone(), &full)?;
    if baseline.stop_reason != "quality-target" {
        return Err("baseline quality target not reached".into());
    }
    let mut rows = Vec::new();
    let mut best = [(f64::INFINITY, vec![], 0.0), (f64::INFINITY, vec![], 0.0)];
    for (player, best_choice) in best.iter_mut().enumerate() {
        for bets in [
            vec![0.2, 0.5],
            vec![0.33, 0.75],
            vec![0.5, 1.0],
            vec![0.75, 1.2],
        ] {
            for third in [0.5, 1.0] {
                let mut menus = full.clone();
                menus.bets[player] = bets.clone();
                menus.three_bets[player] = vec![third];
                let report = solve_river(input.clone(), &menus)?;
                if report.stop_reason != "quality-target" {
                    return Err("subset quality target not reached".into());
                }
                let loss =
                    (baseline.centered_root_ev[player] - report.centered_root_ev[player]) as f64;
                // Keep raw signed loss and solver uncertainty. Negative values within quality noise are not improvements.
                rows.push(json!({"restrictedPlayer":player,"bets":bets,"threeBet":third,"otherPlayerFull":true,"centeredRootEv":report.centered_root_ev,"lossCentibb":loss,"exploitability":report.exploitability,"iterations":report.iterations,"elapsedMs":report.elapsed_ms}));
                if loss < best_choice.0 - 2.0 * (baseline.exploitability as f64 + 0.01) {
                    *best_choice = (loss, bets.clone(), third);
                }
            }
        }
    }
    let selected = TreeMenus {
        bets: [best[0].1.clone(), best[1].1.clone()],
        three_bets: [vec![best[0].2], vec![best[1].2]],
    };
    let final_report = solve_river(input.clone(), &selected)?;
    let value = json!({"protocolVersion":"riverline-bounded-tree-pilot/1","input":input,"baseline":{"centeredRootEv":baseline.centered_root_ev,"exploitability":baseline.exploitability,"iterations":baseline.iterations,"elapsedMs":baseline.elapsed_ms},"candidates":rows,"selected":{"bets":selected.bets,"threeBets":selected.three_bets,"status":"provisional-differences-below-quality-resolution","inputSha256":format!("{:x}",Sha256::digest(serde_json::to_vec(&json!({"input":input,"bets":selected.bets,"threeBets":selected.three_bets}))?))},"final":{"centeredRootEv":final_report.centered_root_ev,"exploitability":final_report.exploitability,"stopReason":final_report.stop_reason},"selectionScope":"four-bet-pairs-times-two-3bet-sizes-per-player-not-exhaustive","selectionNoiseBoundCentibb":baseline.exploitability+0.01,"elapsedSeconds":start.elapsed().as_secs_f64()});
    file.write_all(&serde_json::to_vec_pretty(&value)?)?;
    Ok(())
}
