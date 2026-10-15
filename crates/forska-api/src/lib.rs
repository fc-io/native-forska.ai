//! Client for the forska.ai review API, plus a synthetic demo backend.

mod client;
pub mod demo;
mod types;

pub use client::{ApiError, Backend, HttpBackend, Result};
pub use types::*;
