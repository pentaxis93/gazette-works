//! Gazette's newsroom runtime: the machinery under the charter and craft.

pub mod article;
pub mod bindings;
pub mod cli;
pub mod config;
pub mod doctrine;
pub mod error;
pub mod handover;
pub mod ids;
pub mod json;
pub mod png_check;
pub mod render;
pub mod roles;
pub mod store;

pub use error::{Context, Error, Result};
