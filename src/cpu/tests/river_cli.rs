#![cfg(all(windows, target_pointer_width = "64"))]
use std::process::{Command, Output};

fn run(guarded: bool, board: &str, combo: &str, rounds: &str, goal: &str) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_riverline-independent"));
    if guarded {
        cmd.args(["--memory-limit", "134217728"]);
    }
    cmd.args([
        "river-cpu-review",
        board,
        "1000",
        "4000",
        "1",
        combo,
        "KsKd:1,7c7d:0.7",
        "1/3300/5000/-/5000",
        rounds,
        goal,
    ])
    .output()
    .unwrap()
}
const BOARD: &str = "Qh,8c,3d,6s,2c";
const OOP: &str = "AhQd:1,Tc9c:0.5";

#[test]
fn guarded_fixed_river_emits_true_actions_and_no_deal() {
    let result = run(true, BOARD, OOP, "500", "1");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(result.stderr.starts_with(b"memory-limit\t134217728\n"));
    let t = String::from_utf8(result.stdout).unwrap();
    assert!(t.starts_with("river-policy\t2\t160\ngame\t1000\n"));
    assert_eq!(t.lines().filter(|l| l.starts_with("board\t")).count(), 5);
    assert!(!t
        .lines()
        .any(|l| l.starts_with("chance\t") || l.starts_with("deal\t")));
    assert!(t.contains("\tRaise(1160)\n"));
    assert!(t.lines().last().unwrap().starts_with("values\t"));
}

#[test]
fn guard_invalid_input_and_unmet_quality_never_write_a_snapshot() {
    for result in [
        run(false, BOARD, OOP, "500", "1"),
        run(true, "Qh,8c,3d,6s,6s", OOP, "500", "1"),
        run(true, BOARD, "Ah2c:1,Tc9c:0.5", "500", "1"),
        run(true, BOARD, OOP, "1", "0"),
    ] {
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
    }
}
