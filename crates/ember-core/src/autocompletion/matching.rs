//! Fuzzy matching, for suggestions and the command palette.
//!
//! A [`Matcher`] ranks candidates against what the user has typed.

use std::cmp::Reverse;

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Utf32Str};

/// Ranks candidates against a query. Keep one and reuse it, since it keeps its
/// working memory between calls.
pub struct Matcher {
    matcher: nucleo_matcher::Matcher,
    buffer: Vec<char>,
}

/// A candidate that matched, with how well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match<T> {
    /// The candidate.
    pub item: T,
    /// How good the match is. Higher is better, and scores are only comparable
    /// within one call.
    pub score: u32,
    /// The characters of the candidate's text that matched, as positions in
    /// its characters (not bytes), in order and without repeats. Empty for an
    /// empty query.
    pub indices: Vec<u32>,
}

impl Default for Matcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Matcher {
    /// Creates a matcher.
    pub fn new() -> Self {
        Self {
            matcher: nucleo_matcher::Matcher::new(Config::DEFAULT),
            buffer: Vec::new(),
        }
    }

    /// The candidates that match `query`, best first, and at most `limit`.
    /// Each candidate is a value to return and the text to match against.
    ///
    /// The query is plain text. Each word must match somewhere in the
    /// candidate, in order but not necessarily together, so `wrp` finds
    /// `Write report`, and `rep wr` finds it too. Case is ignored unless the
    /// query has a capital letter, and accents are ignored unless the query has
    /// one. Characters such as `!` or `'` mean only themselves. A backslash
    /// before a space keeps two words together.
    ///
    /// Candidates that score the same stay in the order given, so pass the ones
    /// to prefer first. An empty query matches every candidate with a score of
    /// zero, so it returns the first `limit` as given.
    pub fn rank<T, S: AsRef<str>>(
        &mut self,
        query: &str,
        candidates: impl IntoIterator<Item = (T, S)>,
        limit: usize,
    ) -> Vec<Match<T>> {
        let pattern = Pattern::new(
            query,
            CaseMatching::Smart,
            Normalization::Smart,
            AtomKind::Fuzzy,
        );
        let mut matches: Vec<_> = candidates
            .into_iter()
            .filter_map(|(item, text)| {
                let mut indices = Vec::new();
                let score = pattern.indices(
                    Utf32Str::new(text.as_ref(), &mut self.buffer),
                    &mut self.matcher,
                    &mut indices,
                )?;
                indices.sort_unstable();
                indices.dedup();
                Some(Match {
                    item,
                    score,
                    indices,
                })
            })
            .collect();
        matches.sort_by_key(|found| Reverse(found.score));
        matches.truncate(limit);
        matches
    }
}
