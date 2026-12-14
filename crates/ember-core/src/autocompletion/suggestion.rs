//! Suggestions: what to start, as the user types in the launcher.

use std::collections::HashSet;

use uuid::Uuid;

use crate::{Core, Matcher, Result};

/// Something the user may mean to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    /// The title, which the new task will have.
    pub title: String,
    /// The unfinished to-do it comes from. Start it with
    /// [`Core::start_associated_task`], so the task is linked to it. `None` for
    /// the title of an earlier task.
    pub todo_id: Option<Uuid>,
    /// Which characters of the title matched the query, as in
    /// [`Match::indices`](crate::Match::indices).
    pub indices: Vec<u32>,
}

impl Core {
    /// Up to `limit` suggestions for what the user has typed, best match first.
    ///
    /// They are the titles of unfinished to-dos and of earlier tasks, matched as
    /// by [`Matcher::rank`]. Among equal matches, to-dos come first, by
    /// priority and then due date, followed by earlier tasks, most recent
    /// first. An earlier task whose title is the same as a to-do's, or as a
    /// more recent task's, apart from case, is left out. Away time is never
    /// suggested.
    pub fn suggest(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<Suggestion>> {
        let mut candidates: Vec<(Option<Uuid>, String)> = self
            .db
            .open_todos()?
            .into_iter()
            .map(|todo| (Some(todo.todo_id), todo.todo_title))
            .collect();
        let mut seen: HashSet<String> = candidates
            .iter()
            .map(|(_, title)| title.to_lowercase())
            .collect();
        for title in self.db.recent_titles()? {
            if seen.insert(title.to_lowercase()) {
                candidates.push((None, title));
            }
        }
        let found = Matcher::new().rank(
            query,
            candidates
                .iter()
                .enumerate()
                .map(|(position, (_, title))| (position, title.as_str())),
            limit,
        );
        Ok(found
            .into_iter()
            .map(|found| {
                let (todo_id, title) = &candidates[found.item];
                Suggestion {
                    title: title.clone(),
                    todo_id: *todo_id,
                    indices: found.indices,
                }
            })
            .collect())
    }
}
