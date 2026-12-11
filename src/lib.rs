#![allow(clippy::chunks_exact_to_as_chunks)]

pub mod accounts;
pub mod apply;
pub mod backup;
pub mod env;
pub mod error;
pub mod framestats;
pub mod ini;
pub mod names;
pub mod net;
pub mod presets;
pub mod process;
pub mod save;
pub mod schema;
pub mod app;
pub mod ui;
#[cfg(feature = "screenshot")]
pub mod shot;
