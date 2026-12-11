use std::process::{Command, Output};

fn call(replace: &[(usize, &str)]) -> Output {
    let mut args = [
        "2c,3d,7h,9s",
        "200",
        "300",
        "10",
        "AcAd:1,QcQd:0.5",
        "KcKd:1,AcKs:0.25",
        "0/5000/-/-/-",
        "0/5000/-/-/-",
        "1000",
        "0.2",
    ];
    for &(i, value) in replace {
        args[i] = value;
    }
    Command::new(env!("CARGO_BIN_EXE_turn-export"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn attained_result_is_distinct_from_progress() {
    let out = call(&[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = String::from_utf8(out.stderr).unwrap();
    let final_point = log.lines().last().unwrap().split('\t').collect::<Vec<_>>();
    assert_eq!(final_point[0], "progress");
    assert!(final_point[1].parse::<usize>().unwrap() > 0);
    assert!(final_point[2].parse::<f64>().unwrap() <= 0.2);
    assert!(!out.stdout.is_empty());
}

#[test]
fn bad_input_or_quality_miss_never_emits_snapshot() {
    for (changes, reason) in [
        (vec![(0, "2c,3d,7h,2c")], "invalid turn board"),
        (vec![(4, "AcAd:NaN")], "finite, positive"),
        (vec![(6, "0/5000,5000/-/-/-")], "duplicate size"),
        (
            vec![(4, "AcAd:1,QcQd:0.5,JcJd:1"), (8, "20000")],
            "work budget",
        ),
        (vec![(8, "1"), (9, "0")], "accuracy target not reached"),
    ] {
        let out = call(&changes);
        assert_eq!(out.status.code(), Some(2), "{reason}: {:?}", out.stderr);
        assert!(out.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(reason),
            "{reason}: {:?}",
            out.stderr
        );
    }
}
