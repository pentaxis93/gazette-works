//! Gazette's newsroom runtime: the machinery under the charter and craft.

pub mod article;
pub mod bindings;
pub mod cli;
pub mod config;
pub mod coverage;
pub mod craft;
pub mod doctrine;
pub mod error;
pub mod git;
pub mod handover;
pub mod http;
pub mod ids;
pub mod json;
pub mod newsroom;
pub mod observe;
pub mod png_check;
pub mod publish;
pub mod record;
pub mod render;
pub mod roles;
pub mod store;
pub mod tasks;

#[cfg(test)]
pub(crate) mod test_support;

pub use error::{Context, Error, Result};
