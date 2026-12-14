//! Suggestions: unfinished to-dos and earlier task titles.

mod common;

use common::{Fixture, at};
use ember_core::{Priority, Suggestion, TaskKind, TodoKind};

fn titles(suggestions: &[Suggestion]) -> Vec<&str> {
    suggestions
        .iter()
        .map(|suggestion| suggestion.title.as_str())
        .collect()
}

/// Adds a finished task with this title, `minutes` after the start.
fn earlier(fixture: &Fixture, title: &str, minutes: i64) {
    fixture
        .core
        .add_manual_task(title, None, at(minutes), at(minutes + 5))
        .unwrap();
}

#[test]
fn earlier_titles_are_suggested_most_recent_first() {
    let fixture = Fixture::new();
    fixture.advance(60);
    earlier(&fixture, "Call mum", 0);
    earlier(&fixture, "Call dad", 10);
    earlier(&fixture, "Call gran", 20);
    let found = fixture.core.suggest("call", 10).unwrap();
    assert_eq!(titles(&found), ["Call gran", "Call dad", "Call mum"]);
    assert!(found.iter().all(|suggestion| suggestion.todo_id.is_none()));
    assert_eq!(titles(&fixture.core.suggest("", 2).unwrap()).len(), 2);
}

#[test]
fn a_title_used_twice_is_suggested_once_in_its_latest_spelling() {
    let fixture = Fixture::new();
    fixture.advance(60);
    earlier(&fixture, "write report", 0);
    earlier(&fixture, "Write Report", 10);
    let found = fixture.core.suggest("write", 10).unwrap();
    assert_eq!(titles(&found), ["Write Report"]);
}

#[test]
fn unfinished_todos_are_suggested_with_their_id() {
    let fixture = Fixture::new();
    let todo = fixture
        .core
        .create_todo(
            "Pay rent",
            None,
            None,
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    let mut done = fixture
        .core
        .create_todo(
            "Pay tax",
            None,
            None,
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    done.completed_at = Some(at(0));
    fixture.core.update_todo(&mut done).unwrap();

    let found = fixture.core.suggest("pay", 10).unwrap();
    assert_eq!(titles(&found), ["Pay rent"]);
    assert_eq!(found[0].todo_id, Some(todo.todo_id));
    assert!(!found[0].indices.is_empty());
}

#[test]
fn a_todo_comes_before_an_earlier_task_with_the_same_title() {
    let fixture = Fixture::new();
    fixture.advance(60);
    earlier(&fixture, "pay rent", 0);
    earlier(&fixture, "Pay food", 10);
    let todo = fixture
        .core
        .create_todo(
            "Pay Rent",
            None,
            None,
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    let found = fixture.core.suggest("pay", 10).unwrap();
    assert_eq!(titles(&found), ["Pay Rent", "Pay food"]);
    assert_eq!(found[0].todo_id, Some(todo.todo_id));
}

#[test]
fn todos_are_ordered_by_priority_when_matches_are_equal() {
    let fixture = Fixture::new();
    for (title, priority) in [
        ("Call later", Priority::Later),
        ("Call now", Priority::Now),
        ("Call next", Priority::Next),
    ] {
        fixture
            .core
            .create_todo(title, None, None, None, priority, TodoKind::Manual)
            .unwrap();
    }
    let found = fixture.core.suggest("", 10).unwrap();
    assert_eq!(titles(&found), ["Call now", "Call next", "Call later"]);
}

#[test]
fn away_time_is_not_suggested() {
    let fixture = Fixture::new();
    fixture.core.create_task("Draft", None).unwrap();
    // The computer sleeps without telling the core, which records away time.
    fixture.advance(30);
    fixture.core.heartbeat().unwrap();
    fixture.core.stop_task().unwrap();
    for task in fixture.core.tasks().unwrap() {
        if task.kind() != TaskKind::Away {
            fixture.core.delete_task(task.task_id).unwrap();
        }
    }
    assert_eq!(fixture.core.tasks().unwrap().len(), 1);
    assert!(fixture.core.suggest("draft", 10).unwrap().is_empty());
}
