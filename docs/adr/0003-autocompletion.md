# 3. Fuzzy matching

Status: accepted

## Context

Ember matches what the user types against a list in two places: suggestions for what to start in the launcher, and the commands in the command palette. Both should feel the same, so there should be one matcher. It has to handle partial input such as `wrp` for `Write report`, several words in any order, accents and case, and it has to say which characters matched so that the interface can highlight them.

Lists are small: the distinct titles of a person's past tasks and their unfinished to-dos, or a few dozen commands. The search runs to completion on every keystroke.

## Decision

**Use the `nucleo-matcher` crate**, which scores fuzzy matches in the way fzf and the Helix editor do, with full Unicode handling.

**The query is plain text.** Each word must match, in order but not together. Case is ignored unless the query has a capital, and accents are ignored unless the query has one. Characters that some matchers treat as operators, such as `!`, `'` and `^`, mean only themselves, because they can start a task title.

**Equal scores keep the order the candidates were given.** The caller decides which to prefer by passing them in that order. Suggestions pass unfinished to-dos first, by priority and due date, then earlier titles, most recent first. An empty query matches everything with a score of zero, so it returns the candidates as given.

**`Core::suggest(query, limit)` suggests what to start.** Each suggestion has a title, the ID of the unfinished to-do it comes from if there is one, and the matched positions. A to-do is started with `start_associated_task`, so the task is linked to it, and a past title starts a plain task. An earlier task with the same title as a to-do, or as a more recent task, apart from case, is left out. Away time is never suggested.

## Alternatives considered

- **`nucleo`**, the higher-level crate. Rejected. It adds a thread pool and a live list that results are polled from, which suits millions of items arriving while the user types. Our lists are small enough to match synchronously, which is also simpler to test. It can replace the inside of the module later without changing its interface.
- **`fuzzy-matcher`**, which is MIT licensed. Rejected for its weaker scoring and slower upkeep.
- **Substring matching written by hand.** Rejected. It would have to be redone for fuzzy matching, handling accents and highlighting, and the command palette needs those from the start.
- **Frequency in the ranking.** Left out. It only changes the order candidates are passed in, so it can be added later without a new interface, once there is real use to tune it on.

## Consequences

- Scores reflect the quality of the match, not the length of the text. A clean match of `report` scores the same in `Report` and in `Read the email report`. Order among such ties comes from the order of the candidates, which is recency for titles.
- Match positions are counts of characters, not bytes, so an interface that highlights must use the same unit.
- A new dependency, with a small number of its own (`memchr` and `unicode-segmentation`).
- Suggestions come from one query each for to-dos and past titles, and matching runs in memory. That is fast for thousands of titles but not meant for millions.
