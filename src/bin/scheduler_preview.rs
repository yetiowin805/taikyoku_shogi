//! Preview new pairs on a private copy of an adaptive scheduler checkpoint.
use taikyoku_shogi::training::{rolling_policy, tournament::TourneyState};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let state: TourneyState = serde_json::from_reader(std::io::stdin().lock())?;
    serde_json::to_writer(std::io::stdout().lock(), &rolling_policy::preview(state)?)?;
    Ok(())
}
