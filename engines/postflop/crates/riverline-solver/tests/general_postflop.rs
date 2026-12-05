use riverline_solver::general_postflop::{
    build_compressed_postflop, build_general_postflop, run_compressed_postflop,
    run_general_postflop, GeneralPostflopInput,
};
use riverline_solver::turn::{query_turn, Step};

fn input() -> GeneralPostflopInput {
    serde_json::from_value(serde_json::json!({
        "schemaVersion":8,"caseId":"general8-independent-oracle",
        "board":["2c","3d","7h","9s","Jc"],"pot":200,"stack":1000,
        "ranges":[{"AcAd":1.0,"QcQd":0.5},{"KcKd":1.0}],
        "streetMenus":{
            "flop":[{"bet":"","raise":""},{"bet":"","raise":""}],
            "turn":[{"bet":"","raise":""},{"bet":"","raise":""}],
            "river":[{"bet":"100c","raise":""},{"bet":"","raise":""}]
        },
        "limits":{"maxIterations":10000,"targetExploitability":0.001,"maxMemoryBytes":268435456,"maxSeconds":30},
        "locks":[]
    })).unwrap()
}

fn hand_index(cards: &[String], first: &str, second: &str) -> usize {
    cards
        .iter()
        .position(|combo| combo.contains(first) && combo.contains(second))
        .unwrap()
}

#[test]
fn river_value_bluff_game_matches_independent_closed_form_equilibrium() {
    // Complete river order is AA > KK > QQ. No card evaluator is used as oracle.
    // Pot P=200, bet B=100: defender calls P/(P+B)=2/3; bettor bluffs N/3.
    // Nuts mass N=1 and bluff mass .5 => bluff hand bets 2/3, value bets 1.
    // Bettor absolute value is [200+100*(2/3)]/1.5 = 1600/9.
    let (mut game, report) = run_general_postflop(input(), || false, |_, _| {}).unwrap();
    assert_eq!(report.stop_reason, "quality-target");
    assert_eq!(
        report.target_model.as_deref(),
        Some("hu-general-postflop/8")
    );
    assert_eq!(
        report.value_model.as_deref(),
        Some("exact-postflop-runouts-all-street-menus/8")
    );
    let root = query_turn(&mut game, &[]).unwrap();
    assert_eq!(root.actions, ["Check", "Bet(100)"]);
    let nuts = hand_index(&root.private_cards[0], "Ac", "Ad");
    let bluff = hand_index(&root.private_cards[0], "Qc", "Qd");
    let width = root.private_cards[0].len();
    assert!((root.strategy[width + nuts] - 1.0).abs() < 0.002);
    assert!((root.strategy[width + bluff] - 2.0 / 3.0).abs() < 0.002);
    let facing = query_turn(&mut game, &[Step::Action { index: 1 }]).unwrap();
    assert_eq!(facing.actions, ["Fold", "Call"]);
    assert!((facing.strategy[1] - 2.0 / 3.0).abs() < 0.002);
    assert!((report.centered_root_ev[0] - (1600.0 / 9.0 - 100.0)).abs() < 0.05);
    assert!((report.centered_root_ev[0] + report.centered_root_ev[1]).abs() < 0.001);
}

#[test]
fn turn_integrates_real_future_menus_chance_mass_and_known_runout_value() {
    let mut i = input();
    i.board.pop();
    i.ranges[0].remove("QcQd");
    i.street_menus.river[0].bet = "50%,100%".into();
    i.street_menus.river[0].raise = "200c1r".into();
    i.street_menus.river[1].bet = "25%,75%".into();
    i.street_menus.river[1].raise = "200c1r".into();
    let (mut game, report) = run_general_postflop(i, || false, |_, _| {}).unwrap();
    assert_eq!(report.stop_reason, "quality-target");
    // Four private cards and four board cards leave 44 rivers. Only two kings
    // beat AA; with singleton common-knowledge ranges no worse hand pays value.
    assert!((report.centered_root_ev[0] - (200.0 * 42.0 / 44.0 - 100.0)).abs() < 0.05);
    let checks = vec![Step::Action { index: 0 }, Step::Action { index: 0 }];
    let chance = query_turn(&mut game, &checks).unwrap();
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
    let mut river = checks;
    river.push(Step::Deal { card: "4c".into() });
    let node = query_turn(&mut game, &river).unwrap();
    assert_eq!(node.actions, ["Check", "Bet(100)", "Bet(200)"]);
    river.push(Step::Action { index: 1 });
    let response = query_turn(&mut game, &river).unwrap();
    assert!(response.actions.iter().any(|a| a.starts_with("Raise(")));
    assert_eq!(response.board.len(), 5);
}

#[test]
fn flop_traverses_two_real_chance_streets_without_implicit_checkdown() {
    let mut i = input();
    i.board = ["As", "Ks", "Qs"].map(String::from).to_vec();
    i.ranges = [[("JsTs".into(), 1.0)].into(), [("7c7d".into(), 1.0)].into()];
    i.limits.max_memory_bytes = 2 * 1024 * 1024 * 1024;
    // A flopped royal remains the nuts on every legal runout. The singleton
    // opponent never pays its river bet, so its absolute value is the pot.
    let (mut game, report) = run_general_postflop(i, || false, |_, _| {}).unwrap();
    assert_eq!(report.stop_reason, "quality-target");
    assert!((report.centered_root_ev[0] - 100.0).abs() < 0.05);
    let mut path = vec![Step::Action { index: 0 }, Step::Action { index: 0 }];
    let turn = query_turn(&mut game, &path).unwrap();
    assert_eq!(turn.kind, "chance");
    assert_eq!(turn.chance_cards.len(), 45);
    path.extend([
        Step::Deal { card: "4c".into() },
        Step::Action { index: 0 },
        Step::Action { index: 0 },
    ]);
    let river = query_turn(&mut game, &path).unwrap();
    assert_eq!(river.kind, "chance");
    assert_eq!(river.chance_cards.len(), 44);
    path.push(Step::Deal { card: "5d".into() });
    assert_eq!(
        query_turn(&mut game, &path).unwrap().actions,
        ["Check", "Bet(100)"]
    );
}

#[test]
fn invalid_menus_ranges_resources_locks_and_cancellation_fail_closed() {
    let mut i = input();
    i.street_menus.river[0].bet = "1%,2%,3%,4%,5%,6%,7%".into();
    assert!(build_general_postflop(&i).is_err());
    let mut i = input();
    i.street_menus.river[0].bet = "0%".into();
    assert!(build_general_postflop(&i).is_err());
    let mut i = input();
    i.limits.max_memory_bytes = 1;
    assert!(build_general_postflop(&i).is_err());
    let mut i = input();
    i.ranges[0].remove("QcQd");
    i.ranges[1] = [("AcKh".into(), 1.0)].into();
    assert!(build_general_postflop(&i).is_err());
    let mut i = input();
    i.schema_version = 7;
    assert!(build_general_postflop(&i).is_err());
    let mut i = input();
    i.locks =
        serde_json::from_value(serde_json::json!([{"path":[],"allocations":{"AcAd":[1.0,0.0]}}]))
            .unwrap();
    assert!(build_general_postflop(&i).is_err());
    assert!(run_general_postflop(input(), || true, |_, _| {}).is_err());
}

#[test]
fn iteration_limit_does_not_become_a_quality_success() {
    let mut i = input();
    i.limits.max_iterations = 1;
    i.limits.target_exploitability = 1e-8;
    let (_, report) = run_general_postflop(i, || false, |_, _| {}).unwrap();
    assert_eq!(report.stop_reason, "iteration-limit");
    assert!(report.exploitability > 1e-8);
}

#[test]
fn worker_cli_and_native_page_bind_schema8_identity_and_independent_values() {
    worker_roundtrip(8);
    worker_roundtrip(9);
}

fn worker_roundtrip(version: u32) {
    use riverline_solver::turn_page::{read_page, PageQuery};
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory =
        std::env::temp_dir().join(format!("riverline-general8-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&directory).unwrap();
    let mut i = input();
    i.schema_version = version;
    let data = serde_json::to_vec(&i).unwrap();
    let input_hash = format!("{:x}", Sha256::digest(&data));
    let source = directory.join("input.json");
    std::fs::write(&source, &data).unwrap();
    let preflight = Command::new(env!("CARGO_BIN_EXE_riverline-solver"))
        .arg(if version == 9 {
            "preflight-compressed-postflop-page"
        } else {
            "preflight-general-postflop-page"
        })
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        preflight.status.success(),
        "{}",
        String::from_utf8_lossy(&preflight.stderr)
    );
    let legacy = Command::new(env!("CARGO_BIN_EXE_riverline-solver"))
        .arg("preflight-wide-postflop-page")
        .arg(&source)
        .output()
        .unwrap();
    assert!(!legacy.status.success());
    let identity = serde_json::json!({"requestId":"general8","jobId":"general8","attempt":1,"specHash":input_hash});
    let mut child = Command::new(env!("CARGO_BIN_EXE_riverline-solver"))
        .arg(if version == 9 {
            "worker-compressed-postflop-page"
        } else {
            "worker-general-postflop-page"
        })
        .arg(&directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    // Drain both pipes while the worker runs: a full Windows pipe otherwise
    // blocks progress emission and makes the harness manufacture a deadline.
    let mut stdout = child.stdout.take().unwrap();
    let output = std::thread::spawn(move || {
        let mut text = String::new();
        stdout.read_to_string(&mut text).unwrap();
        text
    });
    let mut stderr = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        stderr.read_to_string(&mut text).unwrap();
        text
    });
    writeln!(stdin,"{}",serde_json::json!({"protocolVersion":"riverline-engine/1","operation":"solve","identity":identity})).unwrap();
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed().as_secs() > 35 {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("general8 worker deadline");
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let out = output.join().unwrap();
    let err = errors.join().unwrap();
    assert!(status.success(), "{out};{err}");
    let events: Vec<serde_json::Value> = out
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(events.last().unwrap()["kind"], "completed");
    assert_eq!(events.last().unwrap()["identity"], identity);
    let summary: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("summary.json")).unwrap()).unwrap();
    assert_eq!(
        summary["input"],
        serde_json::from_slice::<serde_json::Value>(&data).unwrap()
    );
    assert_eq!(
        summary["targetModel"],
        if version == 9 {
            "hu-compressed-postflop/9"
        } else {
            "hu-general-postflop/8"
        }
    );
    let native = directory.join("solution.bin");
    let native_hash = format!("{:x}", Sha256::digest(std::fs::read(&native).unwrap()));
    let mut request = PageQuery {
        schema_version: version,
        native_sha256: native_hash,
        input_sha256: input_hash,
        path: vec![],
        max_memory_bytes: 268435456,
        player: 0,
        indices: vec![0, 1],
    };
    let root = read_page(&native, &request).unwrap();
    assert_eq!(root["schemaVersion"], version);
    assert_eq!(
        root["node"]["actions"],
        serde_json::json!(["Check", "Bet(100)"])
    );
    let probability = root["aggregate"]["frequencies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["frequency"].as_f64().unwrap())
        .sum::<f64>();
    assert!((probability - 1.0).abs() < 1e-6);
    let value = root["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["ev"].as_f64().unwrap() * r["compatibleMass"].as_f64().unwrap())
        .sum::<f64>()
        / root["aggregate"]["denominator"].as_f64().unwrap();
    assert!((value - 1600.0 / 9.0).abs() < 0.05);
    request.schema_version = 7;
    assert!(read_page(&native, &request).is_err());
    request.schema_version = version;
    request.input_sha256 = "0".repeat(64);
    assert!(read_page(&native, &request).is_err());
    drop(stdin);
    for file in ["input.json", "summary.json", "solution.bin"] {
        std::fs::remove_file(directory.join(file)).unwrap();
    }
    std::fs::remove_dir(directory).unwrap();
}

#[test]
fn compressed_river_preserves_closed_form_mix_ev_and_legacy_domain() {
    let mut i = input();
    i.schema_version = 9;
    i.limits.max_memory_bytes = 4 * 1024 * 1024 * 1024;
    assert!(build_general_postflop(&i).is_err());
    let g = build_compressed_postflop(&i).unwrap();
    let expected_memory = g.memory_usage().1;
    assert!(expected_memory < g.memory_usage().0);
    let (mut game, report) = run_compressed_postflop(i.clone(), || false, |_, _| {}).unwrap();
    assert_eq!(game.is_memory_allocated(), Some(true));
    assert_eq!(report.memory_bytes, expected_memory);
    assert_eq!(report.stop_reason, "quality-target");
    assert_eq!(
        report.target_model.as_deref(),
        Some("hu-compressed-postflop/9")
    );
    let root = query_turn(&mut game, &[]).unwrap();
    let nuts = hand_index(&root.private_cards[0], "Ac", "Ad");
    let bluff = hand_index(&root.private_cards[0], "Qc", "Qd");
    let width = root.private_cards[0].len();
    assert!((root.strategy[width + nuts] - 1.0).abs() < 0.002);
    assert!((root.strategy[width + bluff] - 2.0 / 3.0).abs() < 0.002);
    let facing = query_turn(&mut game, &[Step::Action { index: 1 }]).unwrap();
    assert!((facing.strategy[1] - 2.0 / 3.0).abs() < 0.002);
    assert!((report.centered_root_ev[0] - (1600.0 / 9.0 - 100.0)).abs() < 0.05);
    assert!((report.centered_root_ev[0] + report.centered_root_ev[1]).abs() < 0.001);
    i.schema_version = 8;
    assert!(build_compressed_postflop(&i).is_err());
    assert!(
        build_general_postflop(&i).is_err(),
        "old schema8 still rejects a 4GiB budget"
    );
    i.schema_version = 9;
    i.limits.max_memory_bytes += 1;
    assert!(build_compressed_postflop(&i).is_err());
    i.limits.max_memory_bytes -= 1;
    assert!(run_compressed_postflop(i.clone(), || true, |_, _| {}).is_err());
    i.limits.max_iterations = 1;
    i.limits.target_exploitability = 1e-8;
    let (_, limited) = run_compressed_postflop(i, || false, |_, _| {}).unwrap();
    assert_eq!(limited.stop_reason, "iteration-limit");
}

#[test]
fn compressed_turn_preserves_independent_runout_value_and_future_actions() {
    let mut i = input();
    i.schema_version = 9;
    i.board.pop();
    i.ranges[0].remove("QcQd");
    i.street_menus.river[0].bet = "50%,100%".into();
    i.street_menus.river[0].raise = "200c1r".into();
    i.street_menus.river[1].bet = "25%,75%".into();
    i.street_menus.river[1].raise = "200c1r".into();
    let (mut game, report) = run_compressed_postflop(i, || false, |_, _| {}).unwrap();
    assert_eq!(report.stop_reason, "quality-target");
    assert!((report.centered_root_ev[0] - (200.0 * 42.0 / 44.0 - 100.0)).abs() < 0.05);
    let path = vec![
        Step::Action { index: 0 },
        Step::Action { index: 0 },
        Step::Deal { card: "4c".into() },
    ];
    let node = query_turn(&mut game, &path).unwrap();
    assert_eq!(node.actions, ["Check", "Bet(100)", "Bet(200)"]);
}

#[test]
fn compressed_flop_preserves_known_nuts_across_both_chance_streets() {
    let mut i = input();
    i.schema_version = 9;
    i.board = ["As", "Ks", "Qs"].map(String::from).to_vec();
    i.ranges = [[("JsTs".into(), 1.0)].into(), [("7c7d".into(), 1.0)].into()];
    let (mut game, report) = run_compressed_postflop(i, || false, |_, _| {}).unwrap();
    assert_eq!(report.stop_reason, "quality-target");
    assert!((report.centered_root_ev[0] - 100.0).abs() < 0.05);
    let path = vec![
        Step::Action { index: 0 },
        Step::Action { index: 0 },
        Step::Deal { card: "4c".into() },
        Step::Action { index: 0 },
        Step::Action { index: 0 },
    ];
    let river = query_turn(&mut game, &path).unwrap();
    assert_eq!(river.kind, "chance");
    assert_eq!(river.chance_cards.len(), 44);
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
