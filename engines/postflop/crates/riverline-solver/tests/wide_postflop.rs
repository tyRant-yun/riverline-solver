use riverline_solver::explicit::RiverAction;
use riverline_solver::turn::{query_turn, Step};
use riverline_solver::wide_postflop::{build_wide_postflop, run_wide_postflop, WidePostflopInput};

fn input() -> WidePostflopInput {
    serde_json::from_value(serde_json::json!({
        "schemaVersion":7,"caseId":"wide-postflop-test","board":["2c","7d","Jh"],
        "pot":200,"stack":2000,"ranges":[{"AcAd":1.0,"QcQd":0.5},{"KcKd":1.0,"TcTd":0.25}],
        "treeLines":[[{"kind":"bet","amount":100}],[{"kind":"bet","amount":200}]],
        "turnBets":[0,0],"riverBets":[0,0],
        "limits":{"maxIterations":1000,"targetExploitability":0.001,"maxMemoryBytes":268435456,"maxSeconds":30}
    })).unwrap()
}

#[test]
fn explicit_current_street_sizes_raises_and_typed_future_paths_are_exact() {
    let mut i = input();
    i.tree_lines
        .push(vec![RiverAction::Check, RiverAction::Bet { amount: 125 }]);
    i.tree_lines.push(vec![
        RiverAction::Bet { amount: 100 },
        RiverAction::Raise { amount: 350 },
    ]);
    i.tree_lines.push(vec![
        RiverAction::Bet { amount: 100 },
        RiverAction::Raise { amount: 350 },
        RiverAction::AllIn { amount: 2000 },
    ]);
    let (mut game, report) = run_wide_postflop(i, || false, |_, _| {}).unwrap();
    assert_eq!(
        report.value_model.as_deref(),
        Some("exact-postflop-runouts-current-street-tree")
    );
    assert_eq!(report.target_model.as_deref(), Some("hu-wide-postflop/7"));
    assert_eq!(
        query_turn(&mut game, &[]).unwrap().actions,
        ["Check", "Bet(100)", "Bet(200)"]
    );
    assert_eq!(
        query_turn(&mut game, &[Step::Action { index: 0 }])
            .unwrap()
            .actions,
        ["Check", "Bet(125)"]
    );
    assert_eq!(
        query_turn(&mut game, &[Step::Action { index: 1 }])
            .unwrap()
            .actions,
        ["Fold", "Call", "Raise(350)"]
    );
    assert_eq!(
        query_turn(
            &mut game,
            &[Step::Action { index: 1 }, Step::Action { index: 2 }]
        )
        .unwrap()
        .actions,
        ["Fold", "Call", "AllIn(2000)"]
    );
    let chance = query_turn(
        &mut game,
        &[Step::Action { index: 2 }, Step::Action { index: 1 }],
    )
    .unwrap();
    assert_eq!(chance.kind, "chance");
    let future = query_turn(
        &mut game,
        &[
            Step::Action { index: 2 },
            Step::Action { index: 1 },
            Step::Deal { card: "3s".into() },
        ],
    )
    .unwrap();
    assert_eq!(future.board.len(), 4);
    assert_eq!(future.actions, ["Check"]);
}

#[test]
fn public_prefix_one_hot_locks_preserve_already_conditioned_range_weights() {
    let mut i = input();
    i.locks = serde_json::from_value(serde_json::json!([
        {"path":[],"allocations":{"AcAd":[0,1,0],"QcQd":[0,1,0]}},
        {"path":[0],"allocations":{"KcKd":[1],"TcTd":[1]}},
        {"path":[1],"allocations":{"KcKd":[0,1],"TcTd":[0,1]}},
        {"path":[2],"allocations":{"KcKd":[0,1],"TcTd":[0,1]}}
    ]))
    .unwrap();
    let (mut game, report) = run_wide_postflop(i, || false, |_, _| {}).unwrap();
    assert_eq!(
        report.quality_scope,
        "fixed-constraints-half-constrained-nashconv"
    );
    assert_eq!(report.stop_reason, "quality-target");
    let root = query_turn(&mut game, &[]).unwrap();
    let child = query_turn(&mut game, &[Step::Action { index: 1 }]).unwrap();
    assert_eq!(child.weights, root.weights);
    for p in [0, 1] {
        for j in 0..root.weights[p].len() {
            // Upstream node EV includes the player's sunk investment refund.
            assert!((child.ev[p][j] - child.invested[p] as f32 - root.ev[p][j]).abs() < 1e-3);
        }
    }
}

#[test]
fn rejects_cross_street_additions_implicit_amount_changes_action_overflow_and_legacy_input() {
    let mut i = input();
    i.tree_lines.push(vec![
        RiverAction::Check,
        RiverAction::Check,
        RiverAction::Bet { amount: 100 },
    ]);
    assert!(build_wide_postflop(&i)
        .err()
        .unwrap()
        .contains("leaves the current street"));
    let mut i = input();
    i.tree_lines[0] = vec![RiverAction::Bet { amount: i.stack }];
    assert!(build_wide_postflop(&i).is_err());
    let mut i = input();
    i.tree_lines = (1..=16)
        .map(|n| vec![RiverAction::Bet { amount: n * 10 }])
        .collect();
    assert!(build_wide_postflop(&i)
        .err()
        .unwrap()
        .contains("more than 16 actions"));
    let mut i = input();
    i.turn_bets = [1900, 0];
    assert!(build_wide_postflop(&i).err().unwrap().contains("clamping"));
    let mut i = input();
    i.board.push("3s".into());
    i.turn_bets = [100, 0];
    assert!(build_wide_postflop(&i).is_err());
    let mut i = input();
    i.schema_version = 6;
    assert!(build_wide_postflop(&i).is_err());
    let mut i = input();
    i.limits.max_memory_bytes = 1;
    assert!(run_wide_postflop(i, || false, |_, _| {})
        .err()
        .unwrap()
        .contains("budget-exceeded"));
}

#[test]
fn bounded_continuation_bets_remain_on_future_streets_only() {
    let mut i = input();
    i.turn_bets = [250, 0];
    i.river_bets = [500, 0];
    let mut game = build_wide_postflop(&i).unwrap();
    game.allocate_memory(false);
    postflop_solver::finalize(&mut game);
    let node = query_turn(
        &mut game,
        &[
            Step::Action { index: 1 },
            Step::Action { index: 1 },
            Step::Deal { card: "3s".into() },
        ],
    )
    .unwrap();
    assert_eq!(node.actions, ["Check", "Bet(250)"]);
    assert_eq!(node.invested, [100, 100]);
    assert!(build_wide_postflop(&{
        let mut i = i.clone();
        i.river_bets = [1800, 0];
        i
    })
    .is_err());
}

#[test]
fn version7_worker_binds_input_native_and_pages_locked_action_values() {
    use riverline_solver::turn_page::{read_page, PageQuery};
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "riverline-postflop7-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    let mut i = input();
    i.locks = serde_json::from_value(serde_json::json!([
        {"path":[],"allocations":{"AcAd":[0,1,0],"QcQd":[0,1,0]}}
    ]))
    .unwrap();
    let bytes = serde_json::to_vec(&i).unwrap();
    let input_hash = format!("{:x}", Sha256::digest(&bytes));
    let source = directory.join("input.json");
    std::fs::write(&source, bytes).unwrap();
    let preflight = Command::new(env!("CARGO_BIN_EXE_riverline-solver"))
        .arg("preflight-wide-postflop-page")
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        preflight.status.success(),
        "{}",
        String::from_utf8_lossy(&preflight.stderr)
    );
    let legacy = Command::new(env!("CARGO_BIN_EXE_riverline-solver"))
        .arg("preflight-flop-wide-page")
        .arg(&source)
        .output()
        .unwrap();
    assert!(!legacy.status.success());
    let identity = serde_json::json!({"requestId":"postflop7","jobId":"postflop7","attempt":1,"specHash":input_hash});
    let mut child = Command::new(env!("CARGO_BIN_EXE_riverline-solver"))
        .arg("worker-wide-postflop-page")
        .arg(&directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{}", serde_json::json!({"protocolVersion":"riverline-engine/1","operation":"solve","identity":identity})).unwrap();
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed().as_secs() > 45 {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("postflop7 worker deadline");
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    let mut output = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut output)
        .unwrap();
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(status.success(), "stdout={output}; stderr={stderr}");
    let events: Vec<serde_json::Value> = output
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(events.last().unwrap()["kind"], "completed");
    assert_eq!(events.last().unwrap()["identity"], identity);
    let summary: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("summary.json")).unwrap()).unwrap();
    let frozen_input: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&source).unwrap()).unwrap();
    assert_eq!(summary["input"], frozen_input);
    assert_eq!(
        summary["valueModel"],
        "exact-postflop-runouts-current-street-tree"
    );
    assert_eq!(
        summary["qualityScope"],
        "fixed-constraints-half-constrained-nashconv"
    );
    let native = directory.join("solution.bin");
    let native_hash = format!("{:x}", Sha256::digest(std::fs::read(&native).unwrap()));
    let mut request = PageQuery {
        schema_version: 7,
        native_sha256: native_hash,
        input_sha256: input_hash,
        path: vec![],
        max_memory_bytes: 268435456,
        player: 0,
        indices: vec![0, 1],
    };
    let root = read_page(&native, &request).unwrap();
    assert_eq!(
        root["node"]["actions"],
        serde_json::json!(["Check", "Bet(100)", "Bet(200)"])
    );
    assert_eq!(
        root["rows"][0]["strategy"],
        serde_json::json!([0.0, 1.0, 0.0])
    );
    request.path = vec![Step::Action { index: 1 }];
    let child_page = read_page(&native, &request).unwrap();
    assert_eq!(child_page["rows"][0]["weight"], root["rows"][0]["weight"]);
    request.schema_version = 6;
    assert!(read_page(&native, &request).is_err());
    request.schema_version = 7;
    request.indices = vec![0, 0];
    assert!(read_page(&native, &request).is_err());
    drop(stdin);
    for name in ["input.json", "summary.json", "solution.bin"] {
        std::fs::remove_file(directory.join(name)).unwrap();
    }
    std::fs::remove_dir(directory).unwrap();
}
