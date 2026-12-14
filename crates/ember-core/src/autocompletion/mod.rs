//! Autocompletion: fuzzy matching, and suggestions for what to start.
//!
//! The matcher is general, so that the command palette can use it with its own
//! commands. Suggestions use it on the titles of to-dos and earlier tasks.

mod matching;
mod suggestion;

pub use matching::{Match, Matcher};
pub use suggestion::Suggestion;
