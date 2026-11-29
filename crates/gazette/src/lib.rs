//! Gazette's newsroom runtime: the machinery under the charter and craft.

pub mod article;
pub mod bindings;
pub mod budget;
pub mod cli;
pub mod collect;
pub mod config;
pub mod copy_desk;
pub mod corrections;
pub mod coverage;
pub mod craft;
pub mod day;
pub mod doctrine;
pub mod error;
pub mod exercise;
pub mod filing;
pub mod findings;
pub mod git;
pub mod handover;
pub mod http;
pub mod ids;
pub mod interview;
pub mod json;
pub mod look;
pub mod marks;
pub mod newsroom;
pub mod observe;
pub mod opening;
pub mod paper;
pub mod png_check;
pub mod pointers;
pub mod preflight;
pub mod publish;
pub mod published;
pub mod record;
pub mod render;
pub mod roles;
pub mod sandbox;
pub mod statistics;
pub mod store;
pub mod tasks;
pub mod tools;
pub mod world;

#[cfg(test)]
pub(crate) mod test_support;

pub use error::{Context, Error, Result};

pub fn works_revision() -> &'static str {
    env!("GAZETTE_WORKS_REVISION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_works_revision_is_nonempty_and_has_no_whitespace() {
        let revision = super::works_revision();
        assert!(!revision.is_empty());
        assert!(!revision.contains(char::is_whitespace), "{revision:?}");
    }
}
