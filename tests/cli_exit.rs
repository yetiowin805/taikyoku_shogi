use std::process::Command;

#[test]
fn commands_report_failures_to_the_shell_and_help_still_succeeds() {
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_taikyoku_shogi"))
            .args(args)
            .output()
            .unwrap()
    };
    for args in [
        &["eval-trace", "--bad-flag"][..],
        &["loud-grid", "--bad-flag"],
        &["pool", "unknown"],
        &["position", "unknown"],
        &["play", "--depth", "invalid"],
        &["view"],
        &["unknown-command"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(!output.stderr.is_empty(), "{args:?}");
    }
    let help = run(&["--help"]);
    assert!(help.status.success());
    assert!(help.stdout.starts_with(b"Usage:"));
    let protocol = run(&["tournament-game-protocol"]);
    assert!(protocol.status.success());
    assert_eq!(protocol.stdout, b"1\n");
}
