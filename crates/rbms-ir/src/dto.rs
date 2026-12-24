//! Wire DTOs for the rbms IR-superset contract, grouped by the resource each one belongs to.

mod account;
mod chart;
mod folder;
mod match_ticket;
mod query;
mod replay;
mod rival;
mod score;
mod settings;
mod system;
mod trace;

pub use account::*;
pub use chart::*;
pub use folder::*;
pub use match_ticket::*;
pub use query::*;
pub use replay::*;
pub use rival::*;
pub use score::*;
pub use settings::*;
pub use system::*;
pub use trace::*;

pub(crate) fn current_api_version() -> u32 {
    crate::API_VERSION
}
