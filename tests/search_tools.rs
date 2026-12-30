use std::process::Command;

const SPEED: &str = env!("CARGO_BIN_EXE_search_speed");
const Q: &str = env!("CARGO_BIN_EXE_q_blowup_exp");

#[test]
fn focused_search_probes_run_without_private_tournament_files() {
    for (bin, args, marker) in [
        (Q, &["--only=opening", "--time-ms=1"][..], "baseline"),
        (
            SPEED,
            &["--only=midgame", "--time-ms=none", "--repeats=2"][..],
            "repeat=2",
        ),
    ] {
        let output = Command::new(bin)
            .current_dir(env!("CARGO_TARGET_TMPDIR"))
            .args(args)
            .arg("--depth=1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains(marker));
    }
}

#[test]
fn invalid_search_probes_fail_before_producing_results() {
    for (bin, args) in [
        (SPEED, &["--time-ms=typo"][..]),
        (SPEED, &["--time-ms=none", "--time-ms=10"][..]),
        (SPEED, &["--depth=0"][..]),
        (SPEED, &["--model=missing-checkpoint.json"][..]),
        (Q, &["--only=unknown"][..]),
        (Q, &["--only=opening", "--bad"][..]),
    ] {
        let output = Command::new(bin)
            .current_dir(env!("CARGO_TARGET_TMPDIR"))
            .args(args)
            .output()
            .unwrap();
        assert!(
            !output.status.success() && !output.stderr.is_empty() && output.stdout.is_empty(),
            "{args:?}"
        );
    }
}
