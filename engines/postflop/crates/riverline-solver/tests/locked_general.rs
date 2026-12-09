use riverline_solver::{
    locked_general::{run_locked, LockedInput},
    turn::query_turn,
};
fn fixture(turn: bool) -> LockedInput {
    let board = if turn {
        vec!["2c", "7d", "Jh", "9s"]
    } else {
        vec!["2c", "7d", "Jh", "9s", "3h"]
    };
    let menu = serde_json::json!([{"bet":"50%","raise":""},{"bet":"","raise":""}]);
    let empty = serde_json::json!([{"bet":"","raise":""},{"bet":"","raise":""}]);
    serde_json::from_value(serde_json::json!({"protocolVersion":"riverline-locked-general-experimental/1","base":{"schemaVersion":8,"caseId":"locked-independent-oracle","board":board,"pot":200,"stack":2000,"ranges":[{"KcKd":1.0},{"AcAd":1.0}],"streetMenus":{"flop":empty,"turn":if turn{menu.clone()}else{empty.clone()},"river":if turn{empty.clone()}else{menu}},"limits":{"maxIterations":1000,"maxSeconds":5,"maxMemoryBytes":268435456,"targetExploitability":0.0001},"locks":[]},"constraints":[{"path":[],"player":0,"allocations":{"KcKd":[0.25,0.75]}},{"path":[{"kind":"action","index":1}],"player":1,"allocations":{"AcAd":[0.0,1.0]}}]})).unwrap()
}
#[test]
fn river_enumerated_cashflow() {
    let (mut game, report) = run_locked(fixture(false), || false).unwrap();
    let n = query_turn(&mut game, &[]).unwrap();
    assert!((n.ev[0][0] + 75.0).abs() < 0.001);
    assert_eq!(n.strategy, vec![0.25, 0.75]);
    assert!(report.quality_scope.starts_with("constrained"));
}
#[test]
fn turn_enumerated_44_rivers() {
    let (mut game, _) = run_locked(fixture(true), || false).unwrap();
    let n = query_turn(&mut game, &[]).unwrap();
    let oracle = 0.25 * (2.0 / 44.0 * 200.0) + 0.75 * (2.0 / 44.0 * 300.0 - 42.0 / 44.0 * 100.0);
    assert!(
        (n.ev[0][0] - oracle).abs() < 0.001,
        "{} vs {}",
        n.ev[0][0],
        oracle
    );
    assert_eq!(n.strategy, vec![0.25, 0.75]);
}
#[test]
fn rejects_wrong_actor_and_alias() {
    let mut x = fixture(false);
    x.constraints[0].player = 1;
    assert!(run_locked(x, || false).is_err());
    let mut x = fixture(false);
    x.constraints[0]
        .allocations
        .insert("KdKc".into(), vec![0.25, 0.75]);
    assert!(run_locked(x, || false).is_err());
}
#[test]
fn exact_terminal_attribution_matches_cashflow_oracles() {
    for turn in [false, true] {
        let (mut game, _) = run_locked(fixture(turn), || false).unwrap();
        let result = riverline_solver::attribution::attribute(&mut game, &[], 4096).unwrap();
        let row = &result["sides"][0]["rows"][0];
        assert!((row["probabilities"][3].as_f64().unwrap() - 0.25).abs() < 1e-6);
        assert!((row["probabilities"][5].as_f64().unwrap() - 0.75).abs() < 1e-6);
        let expected = if turn {
            0.25 * (2.0 / 44.0 * 200.0) + 0.75 * (2.0 / 44.0 * 300.0 - 42.0 / 44.0 * 100.0)
        } else {
            -75.0
        };
        assert!((row["totalEv"].as_f64().unwrap() - expected).abs() < 0.001);
    }
}
#[test]
fn constrained_opponent_best_response() {
    for turn in [false, true] {
        let mut x = fixture(turn);
        x.constraints.truncate(1);
        let (mut game, report) = run_locked(x, || false).unwrap();
        let n = query_turn(&mut game, &[]).unwrap();
        let expected = if turn {
            0.25 * (2.0 / 44.0 * 200.0) + 0.75 * (2.0 / 44.0 * 300.0 - 42.0 / 44.0 * 100.0)
        } else {
            -75.0
        };
        assert!((n.ev[0][0] - expected).abs() < 0.001);
        assert!(report.iterations > 0);
        assert!(report.exploitability <= 0.0001);
    }
}
#[test]
fn opponent_fold_refunds_uncalled_bet() {
    let mut x = fixture(false);
    x.constraints[1]
        .allocations
        .insert("AcAd".into(), vec![1.0, 0.0]);
    let (mut game, _) = run_locked(x, || false).unwrap();
    let a = riverline_solver::attribution::attribute(&mut game, &[], 4096).unwrap();
    let row = &a["sides"][0]["rows"][0];
    assert!((row["probabilities"][1].as_f64().unwrap() - 0.75).abs() < 1e-6);
    assert!((row["contributions"][1].as_f64().unwrap() - 150.0).abs() < 0.001);
    assert!(riverline_solver::attribution::attribute(&mut game, &[], 1).is_err());
}
#[test]
fn explicit_future_card_lock_preserves_mixing() {
    let mut x = fixture(true);
    x.base.street_menus.river = x.base.street_menus.turn.clone();
    x.base.street_menus.turn =
        serde_json::from_value(serde_json::json!([{"bet":"","raise":""},{"bet":"","raise":""}]))
            .unwrap();
    let path = vec![
        riverline_solver::turn::Step::Action { index: 0 },
        riverline_solver::turn::Step::Action { index: 0 },
        riverline_solver::turn::Step::Deal { card: "4h".into() },
    ];
    x.constraints.truncate(1);
    x.constraints[0].path = path.clone();
    let (mut game, _) = run_locked(x, || false).unwrap();
    let n = query_turn(&mut game, &path).unwrap();
    assert_eq!(n.strategy, vec![0.25, 0.75]);
}
