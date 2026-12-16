// Read-only Music Assistant integration. The worker owns networking; renderers receive plain snapshots.

mod client;
mod protocol;
pub mod types;

pub use client::{Settings, list_players, spawn};
