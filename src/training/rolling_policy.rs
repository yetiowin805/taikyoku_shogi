//! Optional, one-shot adaptive policy. Only the coordinator can commit a game.
//! The input is a private snapshot. The reply cannot replace slots, entrants,
//! control requests, archives, or previously committed pairs.
use super::adaptive::{self, Scheduler};
use super::clock::FischerControl;
use super::tournament::{
    self, GlickoRating, SlotStartMode, SlotStatus, TourneyFormat, TourneyState,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SELECTOR: &str = "TAIKYOKU_POLICY_FILE";
const VERSION: u32 = 1;
const TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug)]
pub(super) struct Publication {
    key: u64,
    idle: bool,
    pub ratings: Vec<u8>,
    pub standings: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    agents: [String; 2],
    reason: String,
    start: SlotStartMode,
    clock: Option<FischerControl>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    protocol: u32,
    request: String,
    scheduler: Scheduler,
    report: serde_json::Value,
    standings: String,
    pair: Option<Proposal>,
}

// Run only in the policy process. A new process recomputes any skipped Rust
// caches from completed evidence. An in-progress game remains a commitment.
fn decide(mut state: TourneyState, claim: bool, request: String) -> Result<Decision, String> {
    if state.format != TourneyFormat::Adaptive || !state.order_neutral_only {
        return Err("expected an adaptive tournament with order-neutral ratings".into());
    }
    tournament::ensure_builtin_ratings(&mut state);
    if let Some(error) = state.runtime_control.ratings_error.take() {
        return Err(error);
    }
    if let Some(error) = state.adaptive.as_ref().and_then(|a| a.error.as_ref()) {
        return Err(error.clone());
    }
    let pair = if claim
        && !state.slots.iter().any(|s| s.status == SlotStatus::Pending)
        && adaptive::claim(&mut state)?.is_some()
    {
        let p = state
            .adaptive
            .as_mut()
            .unwrap()
            .pairs
            .pop()
            .ok_or("missing pair")?;
        let first = &state.slots[state.slots.len() - 2];
        Some(Proposal {
            agents: p.agents,
            reason: p.reason,
            start: first.start_mode,
            clock: first.time_control,
        })
    } else {
        None
    };
    let fit = super::order_neutral::from_state(&state);
    if let Some(err) = fit.error.as_ref() {
        return Err(err.clone());
    }
    let standings = tournament::format_standings_with_fit(&state, &fit);
    let mut scheduler = state.adaptive.ok_or("missing scheduler")?;
    scheduler.pairs.clear();
    scheduler.archived_knockouts.clear();
    scheduler.archived_slots.clear();
    Ok(Decision {
        protocol: VERSION,
        request,
        scheduler,
        report: serde_json::to_value(fit).map_err(|e| e.to_string())?,
        standings,
        pair,
    })
}

#[derive(Deserialize)]
struct PublishedFit {
    ratings: BTreeMap<String, f64>,
    retirement: Retirements,
}

#[derive(Deserialize)]
struct Retirements {
    inactive: BTreeSet<String>,
}

fn apply(
    state: &mut TourneyState,
    mut d: Decision,
    request: &str,
    build: &str,
    claim: bool,
) -> Result<Option<usize>, String> {
    let fit: PublishedFit = serde_json::from_value(d.report.clone())
        .map_err(|e| format!("invalid policy report: {e}"))?;
    let names: BTreeSet<_> = state.entrants.iter().map(|e| e.id.clone()).collect();
    let mut expected = names.clone();
    for slot in state.slots.iter().filter(|s| s.status == SlotStatus::Done) {
        expected.insert(slot.model_a.clone());
        expected.insert(slot.model_b.clone());
    }
    let initial = Scheduler::default();
    let old = state.adaptive.as_ref().unwrap_or(&initial);
    if d.protocol != VERSION
        || d.request != request
        || d.scheduler.version != old.version
        || d.scheduler.error.is_some()
        || d.scheduler.generation_order != old.generation_order
        || !d.scheduler.pairs.is_empty()
        || !d.scheduler.archived_slots.is_empty()
        || !d.scheduler.archived_knockouts.is_empty()
        || !d.report["error"].is_null()
        || !fit.ratings.keys().eq(expected.iter())
        || !fit.ratings.values().all(|r| r.is_finite())
        || !fit.retirement.inactive.is_subset(&names)
    {
        return Err("incompatible policy reply, evidence or roster".into());
    }
    if let Some(p) = &d.pair {
        if !claim
            || p.agents[0] == p.agents[1]
            || p.reason.is_empty()
            || p.agents
                .iter()
                .any(|a| !names.contains(a) || fit.retirement.inactive.contains(a))
            || !(p.clock == state.time_control
                || p.clock == Some(FischerControl::FIFTEEN_PLUS_FIVE))
            || state.slots.iter().any(|s| s.status == SlotStatus::Pending)
        {
            return Err("invalid or out-of-order pair from policy".into());
        }
    }
    // Nothing above mutates the live state. In particular, a malformed pair
    // must not apply an otherwise valid change in who is retired.
    let publication = Publication {
        key: adaptive::evidence_key(state),
        idle: claim && d.pair.is_none(),
        ratings: serde_json::to_vec_pretty(&d.report).map_err(|e| e.to_string())?,
        standings: d.standings,
    };
    let old = state.adaptive.get_or_insert(initial);
    d.scheduler.pairs = std::mem::take(&mut old.pairs);
    d.scheduler.archived_slots = std::mem::take(&mut old.archived_slots);
    d.scheduler.archived_knockouts = std::mem::take(&mut old.archived_knockouts);
    d.scheduler.policy_build = Some(build.into());
    d.scheduler.publication = Some(Arc::new(publication));
    state.adaptive = Some(d.scheduler);
    state.retired = fit.retirement.inactive;
    state.elo = fit.ratings;
    state.ratings = state
        .elo
        .iter()
        .map(|(k, &r)| (k.clone(), GlickoRating { r, rd: 0. }))
        .collect();
    state.runtime_control.ratings_error = None;
    Ok(d.pair
        .map(|p| adaptive::commit_pair(state, p.agents, p.reason, p.start, p.clock)))
}

fn signature(input: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(input))
}

// Private unlinked files avoid deadlock if a helper stops consuming its input,
// fills a pipe, or fails mid-response. Both handles die with this invocation.
fn scratch() -> std::io::Result<File> {
    let path = std::env::temp_dir().join(format!(
        "taikyoku-policy-{}-{:016x}",
        std::process::id(),
        rand::random::<u64>()
    ));
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(&path)?;
    fs::remove_file(path)?;
    Ok(file)
}

fn exchange(binary: &Path, input: &[u8], claim: bool) -> std::io::Result<Decision> {
    let mut request = scratch()?;
    request.write_all(input)?;
    request.rewind()?;
    let mut answer = scratch()?;
    let mut child = Command::new(binary)
        .arg(if claim { "claim-v1" } else { "refresh-v1" })
        .env_remove(SELECTOR)
        .stdin(Stdio::from(request))
        .stdout(Stdio::from(answer.try_clone()?))
        .spawn()?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                return Err(std::io::Error::other(format!("policy exited {status}")));
            }
            break;
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::other("policy timeout"));
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    if answer.metadata()?.len() > 64 * 1024 * 1024 {
        return Err(std::io::Error::other("policy reply too large"));
    }
    answer.rewind()?;
    serde_json::from_reader(std::io::BufReader::new(answer)).map_err(std::io::Error::other)
}

fn invoke(
    state: &mut TourneyState,
    build: &str,
    binary: &Path,
    claim: bool,
) -> Result<Option<usize>, String> {
    let input = serde_json::to_vec(state).map_err(|e| e.to_string())?;
    let answer = exchange(binary, &input, claim).map_err(|e| format!("policy {build}: {e}"))?;
    apply(state, answer, &signature(&input), build, claim)
}

fn selected(state: &mut TourneyState, path: &Path, claim: bool) -> Result<Option<usize>, String> {
    if !path.is_absolute() {
        return Err(format!("{SELECTOR} requires an absolute path"));
    }
    let id = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let build = id.trim();
    if build.len() != 64 || !build.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid policy ID".into());
    }
    if let Some(a) = &state.adaptive {
        if a.policy_build.as_deref() == Some(build)
            && a.error.is_none()
            && state.runtime_control.ratings_error.is_none()
            && a.publication
                .as_ref()
                .is_some_and(|p| (!claim || p.idle) && p.key == adaptive::evidence_key(state))
        {
            return Ok(None);
        }
    }
    let binary = path.with_file_name(format!("policy-{build}"));
    if super::game_process::file_hash(&binary)? != build {
        return Err("policy executable changed".into());
    }
    invoke(state, build, &binary, claim)
}

pub(super) fn dispatch(
    state: &mut TourneyState,
    claim: bool,
) -> Option<Result<Option<usize>, String>> {
    if state.format != TourneyFormat::Adaptive || !state.order_neutral_only {
        return None;
    }
    let path = std::env::var_os(SELECTOR)?;
    Some(run_selected(state, Path::new(&path), claim))
}

fn run_selected(
    state: &mut TourneyState,
    path: &Path,
    claim: bool,
) -> Result<Option<usize>, String> {
    if claim {
        // A committed leg is not a new policy choice. Preserve its original
        // pairing, colors, opening, clock and place in the queue.
        if let Some(s) = state
            .slots
            .iter_mut()
            .find(|s| s.status == SlotStatus::Pending)
        {
            s.status = SlotStatus::Running;
            return Ok(Some(s.id));
        }
    }
    selected(state, path, claim)
}

pub(super) fn pause(state: &mut TourneyState, error: String) {
    eprintln!("rolling policy failed: {error}. New assignments paused.");
    if !state.runtime_control.assignments_paused {
        state.runtime_control.assignments_paused = true;
        state.runtime_control.pause_reason = format!("rolling policy failed: {error}");
    }
    state.runtime_control.ratings_error = Some(error.clone());
    state.adaptive.get_or_insert_with(Default::default).error = Some(error);
}

/// Simulate pending legs and the next three new allocations without publishing any decisions.
pub fn preview(mut state: TourneyState) -> Result<Vec<serde_json::Value>, String> {
    tournament::ensure_builtin_ratings(&mut state);
    if let Some(error) = state.runtime_control.ratings_error.take() {
        return Err(error);
    }
    let scheduler = state.adaptive.as_ref().ok_or("expected adaptive state")?;
    let start = scheduler.pairs.len();
    let mut next = vec![];
    // Each claim either consumes a pending leg, creates a new pair, or idles.
    while next.len() < 3 {
        if adaptive::claim(&mut state)?.is_none() {
            break;
        }
        let pairs = &state.adaptive.as_ref().unwrap().pairs;
        if pairs.len() > start + next.len() {
            let p = pairs.last().unwrap();
            next.push(serde_json::json!({
                "agents": p.agents,
                "stage": p.reason,
                "slots": p.slot_ids,
                "max_coverage_gap": adaptive::MAX_COVERAGE_GAP,
                "coverage_individual_progress": true,
            }));
        }
    }
    Ok(next)
}

/// Run the installed protocol, or preflight a candidate against a read-only
/// copy of the current run. Only install changes the selected executable.
pub fn command(args: &[String]) -> Result<(), String> {
    match args {
        [op] if op == "preview-v1" => {
            let state =
                serde_json::from_reader(std::io::stdin().lock()).map_err(|e| e.to_string())?;
            serde_json::to_writer(std::io::stdout().lock(), &preview(state)?)
                .map_err(|e| e.to_string())
        }
        [op] if op == "refresh-v1" || op == "claim-v1" => {
            let mut bytes = Vec::new();
            std::io::stdin()
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            let state = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            let decision = decide(state, op == "claim-v1", signature(&bytes))?;
            serde_json::to_writer(std::io::stdout().lock(), &decision).map_err(|e| e.to_string())
        }
        [action, run, candidate] if action == "check" || action == "install" => {
            let run = Path::new(run);
            let binary = fs::canonicalize(candidate).map_err(|e| e.to_string())?;
            let control = run.join("analysis");
            let selector = control.join("active-policy");
            let build = super::game_process::file_hash(&binary)?;
            let mut snapshot: TourneyState = serde_json::from_slice(
                &fs::read(run.join("state.json")).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            let old = snapshot.retired.clone();
            let slot = invoke(&mut snapshot, &build, &binary, false)?;
            if slot.is_some() {
                return Err("refresh returned a game".into());
            }
            println!(
                "Policy {build}. Retirements +{} and reactivations +{} on this snapshot.",
                snapshot.retired.difference(&old).count(),
                old.difference(&snapshot.retired).count()
            );
            invoke(&mut snapshot, &build, &binary, true)?;
            if action == "install" {
                let target = control.join(format!("policy-{build}"));
                if !target.exists() {
                    // Copy first, then atomically publish a digest. An incomplete
                    // installation must never become the selected program.
                    let bytes = fs::read(&binary).map_err(|e| e.to_string())?;
                    if signature(&bytes) != build {
                        return Err("candidate changed during check".into());
                    }
                    super::durable::write(&target, &bytes, false)?;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        fs::set_permissions(&target, fs::Permissions::from_mode(0o555))
                            .map_err(|e| e.to_string())?;
                    }
                }
                if super::game_process::file_hash(&target)? != build {
                    return Err("invalid stored policy".into());
                }
                super::durable::write(&selector, build.as_bytes(), true)?;
                println!(
                    "Selected {build} for coordinators configured with {SELECTOR}={}",
                    selector.display()
                );
            }
            Ok(())
        }
        _ => Err("usage: tournament_policy check|install RUN_DIR CANDIDATE".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::training::tournament::{build_schedule, TourneyConfig, TourneyEntrant};

    fn fixture() -> TourneyState {
        let mut state = build_schedule(&TourneyConfig {
            format: TourneyFormat::Adaptive,
            time_control: Some(FischerControl::ONE_PLUS_ONE),
            entrants: (0..6)
                .map(|i| TourneyEntrant {
                    id: format!("player-{i}"),
                    model: "unused".to_string(),
                    engine: None,
                    generation: None,
                })
                .collect(),
            ..Default::default()
        });
        state.order_neutral_only = true;
        state
    }

    fn reply(s: &TourneyState, claim: bool) -> Decision {
        // Cross both JSON boundaries. Policy caches are intentionally private.
        let copy = serde_json::from_slice(&serde_json::to_vec(s).unwrap()).unwrap();
        let d = decide(copy, claim, "current".into()).unwrap();
        serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap()
    }

    #[test]
    fn policy_matches_builtin_and_cannot_replace_a_commitment() {
        let mut host = fixture();
        let mut embedded = host.clone();
        tournament::ensure_builtin_ratings(&mut embedded);
        let slot = adaptive::claim(&mut embedded).unwrap();
        let d = reply(&host, true);
        assert_eq!(apply(&mut host, d, "current", "first", true).unwrap(), slot);
        assert_eq!(
            serde_json::to_value(&host.slots).unwrap(),
            serde_json::to_value(&embedded.slots).unwrap()
        );
        assert_eq!(host.elo, embedded.elo);
        assert_eq!(host.retired, embedded.retired);
        assert_eq!(host.slots.len(), 2);
        let original = serde_json::to_value(&host.slots).unwrap();
        let history = serde_json::to_value(&host.adaptive.as_ref().unwrap().pairs).unwrap();
        let d = reply(&host, false);
        apply(&mut host, d, "current", "second", false).unwrap();
        assert_eq!(serde_json::to_value(&host.slots).unwrap(), original);
        assert_eq!(
            serde_json::to_value(&host.adaptive.as_ref().unwrap().pairs).unwrap(),
            history
        );
        // Even an unavailable replacement cannot change a committed return leg.
        let pending_id = host.slots[1].id;
        assert_eq!(
            run_selected(&mut host, Path::new("/missing-selector"), true).unwrap(),
            Some(pending_id)
        );
        assert_eq!(host.slots[1].status, SlotStatus::Running);
        assert_eq!(host.slots.len(), 2);
        assert_ne!(host.slots[0].a_is_black, host.slots[1].a_is_black);
        assert_eq!(host.slots[0].start_seed, host.slots[1].start_seed);
    }

    #[test]
    fn malformed_and_stale_replies_never_apply_partial_updates() {
        let mut host = fixture();
        let before = serde_json::to_vec(&host).unwrap();
        let mut d = reply(&host, true);
        d.pair.as_mut().unwrap().agents[0] = "unknown".into();
        assert!(apply(&mut host, d, "current", "new", true).is_err());
        let d = reply(&host, false);
        assert!(apply(&mut host, d, "previous", "new", false).is_err());
        let mut d = reply(&host, false);
        d.protocol += 1;
        assert!(apply(&mut host, d, "current", "new", false).is_err());
        assert_eq!(before, serde_json::to_vec(&host).unwrap());
    }

    #[test]
    fn refresh_after_a_result_preserves_the_ledger_and_manual_pause() {
        let mut host = fixture();
        let d = reply(&host, true);
        apply(&mut host, d, "current", "first", true).unwrap();
        host.slots[0].status = SlotStatus::Done;
        host.slots[0].game_path = Some("finished.json".into());
        host.slots[0].score_a = Some(0.5);
        let slots = serde_json::to_vec(&host.slots).unwrap();
        host.runtime_control.assignments_paused = true;
        host.runtime_control.pause_reason = "manual".into();
        pause(&mut host, "missing executable".into());
        assert_eq!(host.runtime_control.pause_reason, "manual");
        let d = reply(&host, false);
        apply(&mut host, d, "current", "second", false).unwrap();
        assert_eq!(slots, serde_json::to_vec(&host.slots).unwrap());
        assert!(host.runtime_control.assignments_paused);
        assert!(host.runtime_control.ratings_error.is_none());
        assert_eq!(host.adaptive.unwrap().completed_games, 1);
    }
}
