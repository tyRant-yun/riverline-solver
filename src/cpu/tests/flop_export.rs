use std::process::{Command, Output};

const BASE: [&str; 9] = [
    "2c,3d,7h",
    "200",
    "300",
    "10",
    "AcAd:1,QcQd:0.5",
    "KcKd:1,AcKs:0.25",
    "0/5000/-/-/-",
    "0/2500/-/-/-",
    "0/2500/-/-/-",
];

fn run(input: &[&str; 9], rounds: &str, target: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flop-export"))
        .args(input)
        .args([rounds, target])
        .output()
        .unwrap()
}

fn log(result: &Output) -> &str {
    std::str::from_utf8(&result.stderr).unwrap()
}

#[test]
fn completed_snapshot_contains_full_tree_and_matches_stopping_audit() {
    let out = run(&BASE, "400", "0.2");
    assert!(out.status.success(), "{}", log(&out));
    let data = std::str::from_utf8(&out.stdout).unwrap();
    assert!(data.starts_with("flop-policy\t1\t300\n"));
    let audit = data.lines().last().unwrap().split('\t').collect::<Vec<_>>();
    assert_eq!(audit[0], "values");
    assert_eq!(audit.len(), 6);
    let quality: f64 = audit[5].parse().unwrap();
    assert!((0.0..=0.20).contains(&quality));
    assert!(log(&out).lines().last().unwrap().ends_with(audit[5]));
    let cnt = data
        .lines()
        .filter(|s| {
            ["act\t", "chance\t", "fold\t", "show\t"]
                .iter()
                .any(|p| s.starts_with(p))
        })
        .count();
    assert_eq!(cnt, 57_042);
}

#[test]
fn miss_and_admission_failure_do_not_leak_a_snapshot() {
    let miss = run(&BASE, "1", "0");
    assert_eq!(miss.status.code(), Some(2));
    assert!(miss.stdout.is_empty());
    assert!(log(&miss).contains("accuracy target not reached"));

    let mut wide = BASE;
    wide[4] = "AcAd:1,QcQd:0.5,9c9d:0.4,8h8s:0.9,AhKh:0.6,ThJh:0.4,5c5d:0.8,4h4s:0.8";
    wide[5] = "KcKd:1,AcKs:0.25,JcJd:0.5,6h6s:0.6,AsQs:0.7,TcTd:0.2,8c8d:0.4,5h5s:0.3";
    let rejected = run(&wide, "100", "0.2");
    assert_eq!(rejected.status.code(), Some(2));
    assert!(rejected.stdout.is_empty());
    assert!(log(&rejected).contains("pair-node budget exceeded"));
    assert!(!log(&rejected).contains("progress"));
}

#[test]
fn alternating_reference_charges_both_passes_and_reaches_target_on_matched_work() {
    let args = [
        "2c,3d,7h",
        "200",
        "300",
        "10",
        "AcAd:1,QcQd:0.5,9c9d:0.4,8h8s:0.9",
        "KcKd:1,AcKs:0.25,JcJd:0.5,6h6s:0.6",
        "0/5000/-/-/-",
        "0/2500/-/-/-",
        "0/2500/-/-/-",
    ];
    let solve = |rounds| {
        Command::new(env!("CARGO_BIN_EXE_flop-export"))
            .arg("--alternating-reference")
            .args(args)
            .args([rounds, "0.2"])
            .output()
            .unwrap()
    };
    let reject = solve("400");
    assert_eq!(reject.status.code(), Some(2));
    assert!(reject.stdout.is_empty());
    assert!(log(&reject).contains("work budget exceeded"));
    let out = solve("200");
    assert!(out.status.success(), "{}", log(&out));
    assert!(out.stdout.starts_with(b"flop-policy\t1\t200\n"));
    let values = std::str::from_utf8(&out.stdout)
        .unwrap()
        .lines()
        .last()
        .unwrap();
    let quality = values.split('\t').last().unwrap().parse::<f64>().unwrap();
    assert!((0.0..=0.20).contains(&quality));
}

#[test]
fn shape_diagnostic_is_not_a_snapshot_or_admission() {
    let result = Command::new(env!("CARGO_BIN_EXE_flop-export"))
        .arg("--diagnose-shape")
        .args(BASE)
        .args(["100", "0.20"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", log(&result));
    assert!(result.stderr.is_empty());
    let report = std::str::from_utf8(&result.stdout).unwrap();
    assert!(report.starts_with("flop-shape/1\tnodes=57042\tpairs=3\t"));
    assert!(report.contains("\texact_pair_node_visits=144198\t"));
    assert!(report.contains("\tshowdown_bytes=8112\t"));
    assert!(report.contains("\tforced_decisions=9507"));
}
