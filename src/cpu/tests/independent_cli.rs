use std::process::Command;
#[test]
fn native_identity_and_no_unidentified_solve() {
    let bin = env!("CARGO_BIN_EXE_riverline-independent");
    let result = Command::new(bin).arg("--describe").output().unwrap();
    match option_env!("RIVERLINE_INDEPENDENT_SOURCE_COMMIT") {
        Some(commit)
            if commit.len() == 40
                && commit
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) =>
        {
            assert!(result.status.success());
            assert!(result.stderr.is_empty());
            let reply = String::from_utf8(result.stdout).unwrap();
            assert!(reply.contains("riverline-independent-cli/1"));
            assert!(reply.contains(commit));
            assert!(reply.contains("bounded-river-tsv/2"));
        }
        _ => {
            assert!(!result.status.success());
            assert!(result.stdout.is_empty());
            let reply = String::from_utf8(result.stderr).unwrap();
            assert!(reply.contains("not identified"));
        }
    }
    let bad = Command::new(bin).arg("river").output().unwrap();
    assert!(!bad.status.success() && bad.stdout.is_empty());
}
