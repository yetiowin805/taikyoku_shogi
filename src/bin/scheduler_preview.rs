//! Preview new pairs on a private copy of an adaptive scheduler checkpoint.
use taikyoku_shogi::training::{adaptive, tournament::TourneyState};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut state: TourneyState = serde_json::from_reader(std::io::stdin().lock())?;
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
                "generation_min_score": adaptive::MIN_GENERATION_SCORE,
                "coverage_individual_progress": true,
            }));
        }
    }
    println!("{}", serde_json::to_string(&next)?);
    Ok(())
}
