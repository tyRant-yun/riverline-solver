use std::process::Command;

#[test]
fn target_bounded_export_stops_early_and_refuses_stale_results() {
    let run = |limit: &str, target: &str| {
        Command::new(env!("CARGO_BIN_EXE_river-export"))
            .args(["half-pot", limit, target])
            .output()
            .unwrap()
    };
    let good = run("100000", "0.5");
    assert!(good.status.success());
    let payload = std::str::from_utf8(&good.stdout).unwrap();
    let iteration: usize = payload
        .lines()
        .next()
        .unwrap()
        .split('\t')
        .nth(3)
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..100000).contains(&iteration));
    let quality: f64 = payload
        .lines()
        .last()
        .unwrap()
        .split('\t')
        .last()
        .unwrap()
        .parse()
        .unwrap();
    assert!(quality <= 0.5);
    for failure in [run("1", "0.5"), run("100000", "NaN")] {
        assert!(!failure.status.success());
        assert!(failure.stdout.is_empty());
    }
}

#[test]
fn alternate_river_export_modes_reach_strict_goal_without_changing_wire_format() {
    let run = |mode: &str, fixture: &str, limit: &str| {
        Command::new(env!("CARGO_BIN_EXE_river-export"))
            .args([mode, fixture, limit, "0.20"])
            .output()
            .unwrap()
    };
    for (mode, fixture, limit) in [
        ("--alternating-vanilla", "half-pot", "100000"),
        ("--cfr-plus", "half-pot", "1000"),
        ("--cfr-plus", "asymmetric", "1000"),
    ] {
        let result = run(mode, fixture, limit);
        assert!(result.status.success(), "{:?}", result.stderr);
        let payload = String::from_utf8(result.stdout).unwrap();
        let mut header = payload.lines().next().unwrap().split('\t');
        assert_eq!(header.next(), Some("river-policy"));
        assert_eq!(header.next(), Some("1"));
        assert_eq!(header.next(), Some(fixture));
        let n = header.next().unwrap().parse::<usize>().unwrap();
        assert_eq!(n % 10, 0);
        let report: f64 = payload
            .lines()
            .last()
            .unwrap()
            .split('\t')
            .last()
            .unwrap()
            .parse()
            .unwrap();
        assert!(report <= 0.20);
    }
    let miss = run("--cfr-plus", "half-pot", "1");
    assert!(!miss.status.success());
    assert!(miss.stdout.is_empty());
}
