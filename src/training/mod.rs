//! Local Texel-style training pipeline (pre-cloud).
//!
//! CLI and data layout: `src/training/README.md`. Cloud workers: `deploy/README.md`.

pub mod cli;
mod color_model;
pub(crate) mod durable;
pub mod eval_trace;
pub mod featurize;
pub mod file_pst_grid;
pub mod generations;
mod grid_output;
pub mod hang_q_ab_grid;
pub mod history;
pub mod knockout;
pub mod loud_grid;
pub mod match_harness;
pub mod mobility_seed;
pub mod order_neutral;
pub mod paths;
pub mod pool;
pub mod pst_grid;
pub mod q_rs_grid;
pub mod record;
pub mod replay;
pub mod retirement;
pub mod rolling_policy;
pub mod royal_al_grid;
pub mod royal_s2_grid;
pub mod run_status;
pub mod scale_sample;
pub mod start_gen;
pub mod texel;
pub mod top11_c2_grid;
pub mod top4_mix_grid;
pub mod tournament;
pub mod two_mob_grid;
pub mod two_mob_q_grid;
pub mod worker;

pub mod compute_gate;

pub mod game_process;

pub mod clock;

pub mod top_two;

pub mod runtime_tasks;

pub mod adaptive;
mod scheduling_model;
