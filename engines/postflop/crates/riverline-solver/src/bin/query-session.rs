//! Process-scoped immutable-artifact reader. One cursor, one resident game, no result cache.
use postflop_solver::PostFlopGame;
use riverline_solver::turn::{query_turn, Step};
use riverline_solver::turn_reader::{load_turn, TurnQuery};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};

const RESERVE: u64 = 32 * 1024 * 1024;
#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "camelCase", deny_unknown_fields)]
enum Request {
    Capabilities,
    Open {
        file: String,
        query: TurnQuery,
    },
    OpenLocked {
        file: String,
        query: riverline_solver::locked_artifact::OpenLockedQuery,
    },
    Node {
        path: Vec<Step>,
    },
    Report {
        path: Vec<Step>,
        offset: usize,
        limit: usize,
    },
    Attribution {
        path: Vec<Step>,
        limit: usize,
    },
    Close,
}
struct Resident {
    game: PostFlopGame,
    native: String,
    input: String,
    locked_source: Option<riverline_solver::locked_artifact::LockedSource>,
}
fn dispatch(
    request: Request,
    resident: &mut Option<Resident>,
    budget: u64,
) -> Result<Value, String> {
    match request {
        Request::Capabilities => Ok(
            json!({"protocolVersion":"riverline-query/1","schemas":[4,5,6,7,8,9],"experimental":{"operation":"openLocked","format":riverline_solver::locked_artifact::FORMAT,"inputProtocol":"riverline-locked-general-experimental/1","qualityScope":"constrained-game-upstream-half-nashconv","trainingQualified":false},"maxResidentSolutions":1,"maxPathSteps":24,"maxResponseBytes":RESERVE/2,"budgetBytes":budget,"cancellation":"terminate-process","resultCache":false,"reportChunkLimit":4,"attribution":{"streets":["turn","river"],"maxVisitedNodes":4096,"exact":true}}),
        ),
        Request::Open { file, query } => {
            // Drop before loading: replacement never temporarily retains two trees.
            *resident = None;
            if query.max_memory_bytes > budget.saturating_sub(RESERVE) {
                return Err(
                    "resource-limit: game plus query reserve exceeds session budget".into(),
                );
            }
            let version = query.schema_version;
            let limit = match version {
                4 => 128,
                5 => 16,
                6..=9 => 1176,
                _ => return Err("unsupported-input: session schema".into()),
            };
            let game = load_turn(std::path::Path::new(&file), &query, version, limit)?;
            let bytes = if version == 9 {
                game.memory_usage().1
            } else {
                game.memory_usage().0
            };
            let result = json!({"nativeSha256":query.native_sha256,"inputSha256":query.input_sha256,"gameBytes":bytes,"loads":1,"verifiedFileBytes":std::fs::metadata(&file).map_err(|e|e.to_string())?.len()});
            *resident = Some(Resident {
                game,
                native: query.native_sha256,
                input: query.input_sha256,
                locked_source: None,
            });
            Ok(result)
        }
        Request::OpenLocked { file, query } => {
            *resident = None;
            if query.max_memory_bytes > budget.saturating_sub(RESERVE) {
                return Err("resource-limit: game plus reserve exceeds budget".into());
            }
            let (game, source) =
                riverline_solver::locked_artifact::load(std::path::Path::new(&file), &query)?;
            let bytes = if source.base_schema_version == 9 {
                game.memory_usage().1
            } else {
                game.memory_usage().0
            };
            let result = json!({"nativeSha256":query.native_sha256,"inputSha256":query.input_sha256,"gameBytes":bytes,"loads":1,"source":source});
            *resident = Some(Resident {
                game,
                native: query.native_sha256,
                input: query.input_sha256,
                locked_source: Some(source),
            });
            Ok(result)
        }
        Request::Node { path } => {
            if path.len() > 24 {
                return Err("unsupported-input: path exceeds 24 steps".into());
            }
            let r = resident
                .as_mut()
                .ok_or("not-open: open an immutable solution first")?;
            Ok(
                json!({"nativeSha256":r.native,"inputSha256":r.input,"source":r.locked_source,"node":query_turn(&mut r.game,&path)?}),
            )
        }
        Request::Report {
            path,
            offset,
            limit,
        } => {
            if path.len() >= 24 || !(1..=4).contains(&limit) {
                return Err("unsupported-input: report bounds".into());
            }
            let r = resident.as_mut().ok_or("not-open: open a solution first")?;
            let node = query_turn(&mut r.game, &path)?;
            if node.kind != "chance" {
                return Err("unsupported-input: report requires a chance node".into());
            }
            let total = node.chance_cards.len();
            if offset > total {
                return Err("unsupported-input: report offset".into());
            }
            let mut rows = Vec::new();
            for chance in node.chance_cards.iter().skip(offset).take(limit) {
                let mut child = path.clone();
                child.push(Step::Deal {
                    card: chance.card.clone(),
                });
                let result = match query_turn(&mut r.game, &child) {
                    Ok(n) => {
                        let sides: Vec<_> = (0..2).map(|p| {
                            let mass: f64 = n.compatible_weights[p].iter().map(|&w|w as f64).sum();
                            let avg = |values: &[f32]| (mass > 0.0).then(||values.iter().zip(&n.compatible_weights[p]).map(|(&v,&w)| v as f64*w as f64).sum::<f64>()/mass);
                            let count = n.private_cards[p].len();
                            let frequencies: Option<Vec<f64>> = (mass > 0.0 && n.player == Some(p)).then(||(0..n.actions.len()).map(|a| (0..count).map(|i|n.strategy[a*count+i] as f64*n.compatible_weights[p][i] as f64).sum::<f64>()/mass).collect());
                            json!({"player":p,"compatibleMass":mass,"ev":avg(&n.ev[p]),"equity":avg(&n.equity[p]),"frequencies":frequencies,"coverage":if mass>0.0 {"available"}else{"zero-reach"}})
                        }).collect();
                        json!({"ok":true,"kind":n.kind,"actions":n.actions,"sides":sides})
                    }
                    Err(error) => json!({"ok":false,"error":error}),
                };
                rows.push(json!({"key":{"nativeSha256":r.native,"inputSha256":r.input,"path":path,"card":chance.card},"probability":chance.probability,"result":result}));
            }
            let next = offset + rows.len();
            Ok(
                json!({"nativeSha256":r.native,"inputSha256":r.input,"source":r.locked_source,"path":path,"total":total,"offset":offset,"nextOffset":next,"complete":next==total,"rows":rows}),
            )
        }
        Request::Attribution { path, limit } => {
            let r = resident.as_mut().ok_or("not-open: open a solution first")?;
            Ok(
                json!({"nativeSha256":r.native,"inputSha256":r.input,"source":r.locked_source,"attribution":riverline_solver::attribution::attribute(&mut r.game,&path,limit)?}),
            )
        }
        Request::Close => {
            *resident = None;
            Ok(json!({"closed":true}))
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let budget: u64 = std::env::args()
        .nth(1)
        .ok_or("usage: query-session BUDGET_BYTES")?
        .parse()?;
    if !(RESERVE..=5 * 1024 * 1024 * 1024).contains(&budget) {
        return Err("invalid session budget".into());
    }
    let mut resident = None;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut line = Vec::new();
        let count = input.by_ref().take(65537).read_until(b'\n', &mut line)?;
        if count == 0 {
            break;
        }
        if count > 65536 {
            return Err("request exceeds 64KiB; terminating session".into());
        }
        let result = serde_json::from_slice::<Request>(&line)
            .map_err(|e| format!("invalid-request: {e}"))
            .and_then(|r| dispatch(r, &mut resident, budget));
        let value = match result {
            Ok(result) => json!({"ok":true,"result":result}),
            Err(error) => json!({"ok":false,"error":error}),
        };
        let bytes = serde_json::to_vec(&value)?;
        if bytes.len() as u64 > RESERVE / 2 {
            return Err("response exceeds session reserve".into());
        }
        output.write_all(&bytes)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
    Ok(())
}
