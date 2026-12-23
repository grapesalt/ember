# 4. Notifications

Status: accepted

## Context

Ember sends a few notifications: a gentle reminder when a timer runs long, one shortly before a to-do is due, and one when missed to-dos have been moved to a later time. It must stay low-pressure, so nothing may repeat, pile up or arrive in the middle of the night for someone who has set active hours.

Showing a notification is the application's job, since it depends on the platform. Deciding when one is due is logic about tasks and to-dos, which lives in the core. The application already reports a heartbeat to the core at least once a minute.

## Decision

**The core sends notifications to the application, which does not poll for them.** `Core::notifications()` returns a channel receiver, and the application shows whatever arrives. The core checks what is due on every heartbeat and sends it, so nothing extra needs scheduling. A channel, not a callback, so that the application's handler can never re-enter the core in the middle of one of its transactions.

**There are four kinds**, in `Notification`:

| Kind | When it is sent | Once per |
| --- | --- | --- |
| `LongTimer { task }` | The running task has run longer than `reminder_after` (4 hours by default) | Task |
| `TodoDue { todo }` | A to-do's due time is less than `remind_before` away (5 minutes by default), and no task for it is running | Due date and time the user chose |
| `TodosDeferred { todos }` | Deferral moved to-dos, all together in one notification | To-do, and due date and time the user chose |
| `Interrupted { task }` | A task was cut short by a crash, a sleep of more than 2 minutes or missed heartbeats, see [12](0012-no-away-time.md) | Event. It is not remembered, and it is sent at any hour |

- To-dos with only a date are not announced as due, as they have no time. Missed ones are covered by the deferred notification.
- The reminder comes before the due time, never after. Once the time has passed, the deferral takes over, so the user is not told about a missed to-do twice.
- A to-do whose due time is already closer than `remind_before` when it is created or edited is announced at the next heartbeat.
- The date and time the user chose does not change when a to-do is deferred. A to-do that was announced is therefore not announced again after it is deferred, and changing its due date makes it eligible again.

**Each notification is sent at most once, and the core remembers it.** A `notified (kind, subject, key)` table holds what was sent, and rows go when their task or to-do is deleted. A notification is recorded after it has been handed to the channel, in the same transaction as the check. So it is not repeated after a restart, and not lost when there is no receiver: it is sent once there is one. If the application crashes after receiving it but before showing it, it is lost, which suits an app that prefers a missed reminder to a repeated one.

**Active hours hold notifications back.** Outside the active hours in the settings, nothing is sent. They are sent when the hours start, unless the due time has passed by then.

**Three settings** control them, each switched off with `None`, or `false` for the last: `reminder_after` for the long timer, `remind_before` for the due reminder (at least a minute, so that a heartbeat falls within it), and `notify_deferred` for the moved to-dos.

## Alternatives considered

- **The application polls `due_notifications()`.** Rejected. It means the application must run its own timer and know to call it, which the heartbeat already makes unnecessary.
- **A callback registered with the core.** Rejected, because a callback runs inside the core's transaction and can call back into the core.
- **Acknowledging each notification.** Rejected. It makes a notification repeat after a crash, which is the pestering Ember avoids.
- **Announcing every deferral.** Rejected. A to-do that keeps being missed would produce a notification at every step.

## Consequences

- Notifications only arrive while heartbeats do, which is also true of everything else the core does in time.
- The application cannot change when notifications are sent, apart from the settings.
- A new kind of notification is a new variant and a rule in the core, with no change to how the application receives them.
- Notifications are sent from `heartbeat`, so they are as prompt as the heartbeat interval, at most about a minute late.
