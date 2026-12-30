#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use taikyoku_shogi::training::game_process::file_hash;

#[test]
fn checking_and_switching_a_policy_never_edits_the_live_ledger() {
    let dir = std::env::temp_dir().join(format!(
        "policy-{}-{:016x}",
        std::process::id(),
        rand::random::<u64>()
    ));
    let control = dir.join("analysis");
    fs::create_dir_all(&control).unwrap();
    let state = serde_json::json!({
        "run_id":"policy-test","depth":2,"starts_spec":"opening","seed_base":101,
        "games_per_pair":2,"updated_at":0,"order_neutral_only":true,"format":"adaptive",
        "entrants":[{"id":"player-a","model":"unused"},{"id":"player-b","model":"unused"}],
        "slots":[]
    });
    let snapshot = dir.join("state.json");
    let bytes = serde_json::to_vec(&state).unwrap();
    fs::write(&snapshot, &bytes).unwrap();
    let exe = env!("CARGO_BIN_EXE_tournament_policy");
    let candidate = dir.join("candidate");
    let selector = control.join("active-policy");
    let run = |action: &str| {
        Command::new(exe)
            .args([action])
            .arg(&dir)
            .arg(&candidate)
            .env("TEST_POLICY", exe)
            .status()
            .unwrap()
            .success()
    };
    let write = |body: &str| {
        fs::write(&candidate, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&candidate, fs::Permissions::from_mode(0o755)).unwrap();
    };
    write("exec \"$TEST_POLICY\" \"$@\"");
    assert!(run("check"));
    assert!(!selector.exists());
    assert!(run("install"));
    let first = file_hash(&candidate).unwrap();
    assert_eq!(fs::read_to_string(&selector).unwrap(), first);
    write("echo '{}'"); // Successful exit, invalid policy response.
    assert!(!run("install"));
    assert_eq!(fs::read_to_string(&selector).unwrap(), first);
    write("# second build\nexec \"$TEST_POLICY\" \"$@\"");
    assert!(run("install"));
    assert_eq!(
        fs::read_to_string(&selector).unwrap(),
        file_hash(&candidate).unwrap()
    );
    assert_eq!(
        fs::read_to_string(control.join("active-policy.previous")).unwrap(),
        first
    );
    assert!(control.join(format!("policy-{first}")).is_file());
    assert_eq!(fs::read(snapshot).unwrap(), bytes);
    fs::remove_dir_all(dir).unwrap();
}
