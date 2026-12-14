//! Exporting and deleting all data.

mod common;

use common::{Fixture, TestClock, at};
use ember_core::{Core, Date, Priority, Repeat, Settings, TodoKind};

/// The rows of a CSV text, without the header, as lists of cells.
fn rows(text: &str) -> Vec<Vec<String>> {
    csv::Reader::from_reader(text.as_bytes())
        .records()
        .map(|record| record.unwrap().iter().map(str::to_owned).collect())
        .collect()
}

fn header(text: &str) -> Vec<String> {
    csv::Reader::from_reader(text.as_bytes())
        .headers()
        .unwrap()
        .iter()
        .map(str::to_owned)
        .collect()
}

#[test]
fn tasks_are_exported_with_their_times_and_link() {
    let fixture = Fixture::new();
    fixture.advance(120);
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
    let linked = fixture
        .core
        .add_manual_task_for_todo(todo.todo_id, at(0), at(30))
        .unwrap();
    let plain = fixture
        .core
        .add_manual_task(
            "Read, \"quietly\"",
            Some("line one\nline two"),
            at(60),
            at(75),
        )
        .unwrap();

    let export = fixture.core.export().unwrap();
    assert_eq!(
        header(&export.tasks),
        [
            "id",
            "title",
            "description",
            "kind",
            "start",
            "end",
            "duration_seconds",
            "todo_id"
        ]
    );
    let rows = rows(&export.tasks);
    assert_eq!(rows.len(), 2);
    let row = |id: String| rows.iter().find(|row| row[0] == id).unwrap();
    assert_eq!(
        row(linked.task_id.to_string()),
        &[
            linked.task_id.to_string(),
            "Pay rent".into(),
            "".into(),
            "manual".into(),
            "2026-01-01T09:00:00Z".into(),
            "2026-01-01T09:30:00Z".into(),
            "1800".into(),
            todo.todo_id.to_string(),
        ]
    );
    let plain_row = row(plain.task_id.to_string());
    assert_eq!(plain_row[1], "Read, \"quietly\"");
    assert_eq!(plain_row[2], "line one\nline two");
    assert_eq!(plain_row[7], "");
}

#[test]
fn text_that_a_spreadsheet_would_run_gets_a_quote() {
    let fixture = Fixture::new();
    fixture.advance(60);
    fixture
        .core
        .add_manual_task("=SUM(A1:A9)", Some("@mention"), at(0), at(10))
        .unwrap();
    fixture
        .core
        .add_manual_task("-5 push-ups", None, at(20), at(30))
        .unwrap();
    let rows = rows(&fixture.core.export().unwrap().tasks);
    let titles: Vec<_> = rows.iter().map(|row| row[1].as_str()).collect();
    assert!(titles.contains(&"'=SUM(A1:A9)"));
    assert!(titles.contains(&"'-5 push-ups"));
    assert!(rows.iter().any(|row| row[2] == "'@mention"));
}

#[test]
fn todos_and_settings_are_exported() {
    let fixture = Fixture::new();
    let mut todo = fixture
        .core
        .create_todo(
            "Water plants",
            None,
            Some(Date::constant(2026, 1, 5)),
            None,
            Priority::Now,
            TodoKind::Manual,
        )
        .unwrap();
    todo.kind = TodoKind::Repeating(Repeat::Days { every: 7 });
    fixture.core.update_todo(&mut todo).unwrap();
    fixture
        .core
        .set_app_setting("launcher_hotkey", Some("Cmd+Space"))
        .unwrap();
    fixture
        .core
        .update_settings(&Settings {
            reminder_after: None,
            ..Settings::default()
        })
        .unwrap();

    let export = fixture.core.export().unwrap();
    let todos = rows(&export.todos);
    assert_eq!(todos.len(), 1);
    assert_eq!(
        todos[0],
        [
            todo.todo_id.to_string(),
            "Water plants".into(),
            "".into(),
            "now".into(),
            "2026-01-05".into(),
            "".into(),
            "days:7".into(),
            "2026-01-01T09:00:00Z".into(),
            "".into(),
        ]
    );
    assert_eq!(
        rows(&export.settings),
        [
            ["app.launcher_hotkey", "Cmd+Space"],
            ["reminder_after", "off"]
        ]
    );
}

#[test]
fn deleting_everything_leaves_a_working_empty_core() {
    let fixture = Fixture::new();
    fixture.core.create_task("Write", None).unwrap();
    fixture
        .core
        .create_todo(
            "Call",
            None,
            None,
            None,
            Priority::Later,
            TodoKind::Manual,
        )
        .unwrap();
    fixture.core.set_app_setting("theme", Some("dark")).unwrap();
    fixture
        .core
        .update_settings(&Settings {
            reminder_after: None,
            ..Settings::default()
        })
        .unwrap();

    fixture.core.delete_all_data().unwrap();

    assert!(fixture.core.tasks().unwrap().is_empty());
    assert!(fixture.core.todos().unwrap().is_empty());
    assert!(fixture.core.running_task().unwrap().is_none());
    assert_eq!(fixture.core.app_setting("theme").unwrap(), None);
    assert_eq!(fixture.core.settings().unwrap(), Settings::default());
    fixture.core.create_task("Again", None).unwrap();
    assert_eq!(fixture.core.tasks().unwrap().len(), 1);
}

#[test]
fn deleted_text_is_gone_from_the_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("ember.db");
    let core = Core::open(&path, TestClock::new()).unwrap();
    core.create_todo(
        "Zebra-secret-title",
        None,
        None,
        None,
        Priority::Later,
        TodoKind::Manual,
    )
    .unwrap();
    core.create_task("Zebra-secret-task", None).unwrap();
    core.delete_all_data().unwrap();

    let mut bytes = std::fs::read(&path).unwrap();
    if let Ok(wal) = std::fs::read(folder.path().join("ember.db-wal")) {
        bytes.extend(wal);
    }
    assert!(!bytes.windows(13).any(|window| window == b"Zebra-secret-"));
}
