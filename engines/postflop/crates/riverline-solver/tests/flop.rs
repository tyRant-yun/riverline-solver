use riverline_solver::flop::{build_flop, run_flop, FlopInput};
use riverline_solver::turn::{query_turn, Step};

fn input() -> FlopInput {
    serde_json::from_value(serde_json::json!({
        "schemaVersion":5,"caseId":"flop-test","board":["2c","7d","Jh"],"pot":200,"stack":2000,
        "ranges":[{"AcAd":1.0},{"KcKd":1.0}],"flopBets":[0,0],"turnBets":[0,0],"riverBets":[0,0],
        "limits":{"maxIterations":100,"targetExploitability":0.0001,"maxMemoryBytes":268435456,"maxSeconds":30}
    })).unwrap()
}

fn wide_input() -> FlopInput {
    let mut value = input();
    value.schema_version = 6;
    value.limits.max_memory_bytes = 2 * 1024 * 1024 * 1024;
    let mut deck = vec![];
    for rank in "23456789TJQKA".chars() {
        for suit in "cdhs".chars() {
            let card = format!("{rank}{suit}");
            if !value.board.contains(&card) {
                deck.push(card);
            }
        }
    }
    let mut full = std::collections::BTreeMap::new();
    for i in 0..deck.len() {
        for j in i + 1..deck.len() {
            full.insert(format!("{}{}", deck[i], deck[j]), 1.0);
        }
    }
    assert_eq!(full.len(), 1176);
    value.ranges = [full.clone(), full];
    value
}

#[test]
fn wide_profile_preserves_every_combo_and_pages_a_frozen_native_without_reinterpreting_v5() {
    use riverline_solver::turn_page::{read_page, PageQuery};
    use sha2::{Digest, Sha256};
    let (mut game, report) = run_flop(wide_input()).unwrap();
    assert_eq!(report.stop_reason, "quality-target");
    let root = query_turn(&mut game, &[]).unwrap();
    assert_eq!(root.private_cards[0].len(), 1176);
    assert_eq!(root.private_cards[1].len(), 1176);
    for p in [0, 1] {
        let total: f64 = root.compatible_weights[p].iter().map(|&w| w as f64).sum();
        let equity: f64 = root.compatible_weights[p]
            .iter()
            .zip(&root.equity[p])
            .map(|(&w, &e)| w as f64 * e as f64)
            .sum::<f64>()
            / total;
        assert!((equity - 0.5).abs() < 1e-5);
    }
    let chance = query_turn(
        &mut game,
        &[Step::Action { index: 0 }, Step::Action { index: 0 }],
    )
    .unwrap();
    assert_eq!(chance.chance_cards.len(), 49);
    assert!(chance
        .chance_cards
        .iter()
        .all(|c| (c.probability.unwrap() - 1.0 / 49.0).abs() < 1e-7));
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("riverline-wide-{}-{nonce}.bin", std::process::id()));
    let hash = "a".repeat(64);
    postflop_solver::save_data_to_file(&game, &format!("riverline-turn/6:{hash}"), &path, None)
        .unwrap();
    let native_sha256 = format!("{:x}", Sha256::digest(std::fs::read(&path).unwrap()));
    let mut request = PageQuery {
        schema_version: 6,
        native_sha256,
        input_sha256: hash,
        path: vec![],
        max_memory_bytes: 2 * 1024 * 1024 * 1024,
        player: 0,
        indices: vec![0, 1175],
    };
    let page = read_page(&path, &request).unwrap();
    assert_eq!(page["counts"], serde_json::json!([1176, 1176]));
    assert_eq!(page["rows"][1]["index"], 1175);
    assert_eq!(page["rows"][1]["combo"], root.private_cards[0][1175]);
    request.schema_version = 5;
    assert!(read_page(&path, &request).is_err());
    request.schema_version = 6;
    request.indices = vec![0, 0];
    assert!(read_page(&path, &request).is_err());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn wide_worker_publishes_all_combos_and_legacy_worker_refuses_the_new_profile() {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "riverline-wide-worker-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir(&directory).unwrap();
    let bytes = serde_json::to_vec(&wide_input()).unwrap();
    let small = directory.join("small-input.json");
    let mut small_input = input();
    small_input.schema_version = 6;
    std::fs::write(&small, serde_json::to_vec(&small_input).unwrap()).unwrap();
    let legacy_preflight = Command::new(env!("CARGO_BIN_EXE_riverline-solver"))
        .arg("preflight-flop-page")
        .arg(&small)
        .output()
        .unwrap();
    assert!(
        !legacy_preflight.status.success(),
        "legacy preflight accepted schema6"
    );
    std::fs::remove_file(small).unwrap();
    let hash = format!("{:x}", Sha256::digest(&bytes));
    let identity = serde_json::json!({"requestId":"wide-test","jobId":"wide-test","attempt":1,"specHash":hash});
    for (entry, successful) in [("worker-flop-wide-page", true), ("worker-flop-page", false)] {
        let stage = directory.join(entry);
        std::fs::create_dir(&stage).unwrap();
        let path = stage.join("input.json");
        std::fs::write(&path, &bytes).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_riverline-solver"))
            .arg(entry)
            .arg(&stage)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin,"{}",serde_json::json!({"protocolVersion":"riverline-engine/1","operation":"solve","identity":identity})).unwrap();
        let start = std::time::Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if start.elapsed().as_secs() > 45 {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("wide worker deadline");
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
        let events: Vec<serde_json::Value> = output
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let completed = events.iter().any(|e| e["kind"] == "completed");
        assert_eq!(completed, successful, "events={output}; stderr={stderr}");
        assert_eq!(status.success(), successful);
        if successful {
            assert_eq!(events.last().unwrap()["identity"], identity);
            let summary: serde_json::Value =
                serde_json::from_slice(&std::fs::read(stage.join("summary.json")).unwrap())
                    .unwrap();
            assert_eq!(summary["input"]["schemaVersion"], 6);
            assert_eq!(summary["privateCards"][0].as_array().unwrap().len(), 1176);
            assert_eq!(summary["privateCards"][1].as_array().unwrap().len(), 1176);
            assert!(stage.join("solution.bin").is_file());
        }
        drop(stdin);
        for file in ["input.json", "solution.bin", "summary.json"] {
            let path = stage.join(file);
            if path.is_file() {
                std::fs::remove_file(path).unwrap();
            }
        }
        std::fs::remove_dir(stage).unwrap();
    }
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn flop_two_chance_streets_have_physical_card_probabilities_and_no_future_information() {
    let (mut game, _) = run_flop(input()).unwrap();
    let check = Step::Action { index: 0 };
    let chance = query_turn(&mut game, &[check.clone(), check.clone()]).unwrap();
    assert_eq!(chance.board.len(), 3);
    assert_eq!(chance.kind, "chance");
    assert!(
        (chance
            .chance_cards
            .iter()
            .map(|c| c.probability.unwrap())
            .sum::<f64>()
            - 1.0)
            .abs()
            < 1e-8
    );
    assert_eq!(
        chance
            .chance_cards
            .iter()
            .find(|c| c.card == "Ac")
            .and_then(|c| c.probability)
            .unwrap_or(0.0),
        0.0
    );
    let river = query_turn(
        &mut game,
        &[
            check.clone(),
            check.clone(),
            Step::Deal { card: "3s".into() },
            check.clone(),
            check,
        ],
    )
    .unwrap();
    assert_eq!(river.board.len(), 4);
    assert!(
        (river
            .chance_cards
            .iter()
            .map(|c| c.probability.unwrap())
            .sum::<f64>()
            - 1.0)
            .abs()
            < 1e-8
    );
}

#[test]
fn flop_input_rejects_wrong_board_silent_clamping_and_memory_overrun() {
    let mut i = input();
    i.board.push("3s".into());
    assert!(build_flop(&i).is_err());
    let mut i = input();
    i.flop_bets = [1900, 0];
    i.turn_bets = [200, 0];
    assert!(build_flop(&i).is_err());
    let mut i = input();
    i.limits.max_memory_bytes = 1;
    assert!(run_flop(i).is_err());
}

#[test]
fn frozen_json_input_preserves_binary64_range_weights() {
    // A production source range exposed a one-ULP parse drift in serde_json's
    // default fast parser, invalidating the exact frozen summary binding.
    for token in [
        "0.9998437809731581",
        "9.367831250078833e-11",
        "4.349115981009118e-8",
    ] {
        let expected: f64 = token.parse().unwrap();
        let value: serde_json::Value = serde_json::from_str(token).unwrap();
        assert_eq!(value.as_f64().unwrap().to_bits(), expected.to_bits());
        let encoded = serde_json::to_vec(&value).unwrap();
        let restored: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(restored.as_f64().unwrap().to_bits(), expected.to_bits());
    }
}
