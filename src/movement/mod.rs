pub mod config;
pub mod direction;
pub(crate) mod free_eagle;
pub mod generator;
pub mod irreversible;
mod pieces;
pub mod types;

pub use config::MovementConfig;
pub use generator::MovementGenerator;
pub use irreversible::{move_is_directionally_irreversible, path_has_irreversible_leg};
pub use types::{BlockingMode, MovementCapability};
