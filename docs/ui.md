# Ember UI

Ember is a tray app for tracking time and keeping a to-do list. This document is the specification of the interface as built, with a screenshot of every screen in light and dark.
Sizes are in points at the default interface size (scale 1.0). The user can scale the whole
interface from 0.6 to 1.6 in Settings or with the zoom keys, and every length scales with it.
All names, tasks and hours in the screenshots are sample data.

## Principles

| Principle | What it means in the UI |
|---|---|
| Simple first | One panel, three tabs, one accent color, flat surfaces, thin dividers. |
| No pressure | No streaks, overdue warnings or guilt. A missed to-do moves to the next slot. |
| Stays in the tray | Home, Stats and Settings all live in the panel. There is no separate main window. |
| Keyboard first | A global hotkey opens the launcher. `/` opens commands. |
| Local and private | No account. "Your data stays on this device." Zip export. |
| Leave to the system | Notifications use the operating system's own. |

## Color

The accent is the same in both modes. Text and icons on the accent are white. The theme is
System, Light or Dark, chosen in Settings. System follows the operating system.

| Token | Light | Dark | Used for |
|---|---|---|---|
| `bg` | `#FCF9F4` | `#0D0A0A` | Panel, launcher, menus, dialogs, selected segment |
| `fg` | `#17120F` | `#E9E0D4` | Primary text |
| `mute` | `#6D645D` | `#98908A` | Secondary text, checkbox rings, switch off |
| `line` | `#EAE1D6` | `#2A231F` | Dividers and borders |
| `soft` | `#F3ECE3` | `#1A1513` | Selected tab, secondary buttons, chips, highlighted row, today in the calendar |
| `accent` | `#F8732B` | `#F8732B` | Primary button, timer button, selected day, bars, tray dot |
| `on-accent` | `#FFFFFF` | `#FFFFFF` | Text and icons on accent, switch knob |
| `danger` | `#D93B30` | `#E5493D` | Delete buttons and anything that cannot be undone |
| `bar-secondary` | `#FFB07A` | `#FFB07A` | Non-peak bars in "When you work most", calendar bars under 1h |
| `heat-1` | `#EADFD2` | `#1F160F` | Heatmap: no time |
| `heat-2` | `#FCCFAE` | `#492815` | Heatmap: under 3h 30m |
| `heat-3` | `#F8732B` | `#F8732B` | Heatmap: 3h 30m or more |

### Color rules

- Orange marks the one main action or the thing that is "now". It is not used for tabs.
- Selected tabs and segments are neutral.
- Light mode is a warm off-white, not pure white. Dark text is a warm off-white, not pure white.

### Contrast

| Pair | Ratio |
|---|---|
| `fg` on `bg`, light / dark | 17.7 : 1 / 15.1 : 1 |
| `mute` on `bg`, light / dark | 5.5 : 1 / 6.3 : 1 |
| White on `accent` | 2.8 : 1 |
| `accent` on light `bg` | 2.7 : 1 |

The last two are below the WCAG 3 : 1 guideline for icons, controls and large text. This
affects the white "Save", "Discard" and "Get started" labels most. It is a known trade-off
for keeping this orange. A darker fill behind small white text would fix it.

## Typography

Two families, each with one job. Both are under the SIL Open Font License and bundled with
the app, so it works offline.

| Family | Weights | Job |
|---|---|---|
| **Albert Sans** | 400, 500, 600 | Everything the user types or acts on: task names, tabs, buttons, forms, settings, launcher |
| **Nanum Myeongjo** | 700, letter spacing -0.02em | Things the app says: headings, date and period names, big numbers, the running timer |

**Rule: serif is only for what the app displays. User content is never serif.**

| Style | Family | Size |
|---|---|---|
| Timer | Serif | 44 |
| Welcome title | Serif | 24 |
| Week total | Serif | 26 |
| Trends numbers | Serif | 21 |
| Stats empty-state title | Serif | 18 |
| Home empty-state title, dialog titles | Serif | 17 |
| Trends headline and section headings | Serif | 15 |
| Day and "Top tasks" headings | Serif | 14 |
| Section names | Serif | 13 |
| Launcher and command input | Sans | 24 |
| Current task, "Not tracking" | Sans 500 | 16 |
| Body, tabs | Sans | 14 |
| Rows, buttons, hints, footer | Sans | 13 |
| Metadata | Sans | 11 to 12 |

Times are shown in 24-hour form.

## Layout and spacing

| Element | Size |
|---|---|
| Tray panel | 423 x 644, radius 16, 1px `line` border |
| Launcher | 552 wide, radius 15 |
| Panel position | Under the tray icon, kept 12 from the screen edge, 4 below the menu bar |
| Tab bar | 14 padding, 44 high tabs, 4 gap, divider below |
| Timer block | 36 sides, 36 top, 32 bottom |
| Home list | Rows at least 50 high |
| Edit forms | 33 sides, 29 top and bottom, 20 gap |
| Sections in Stats and Trends | 16 apart, all headings the same size |

**Corner radius:** 3 and 4 bars and heatmap cells, 6 menu choices, 7 small buttons and
steppers, 8 calendar days, toast and rows, 9 buttons, fields and segmented control, 10 menus
and the pickers, 14 dialogs, 16 panel, full circle for the timer button, the clock and the
switch.

## Components

Every control and widget lives in `components/`.

### Controls

| Component | Spec |
|---|---|
| Primary button | 37 high, `accent` fill, white label, radius 9 |
| Secondary button | 37 high, `soft` fill |
| Quiet button | No fill, `mute` text |
| Danger button | `danger` fill, white label |
| Timer button | 56 circle, `accent`, white stop or play icon |
| Checkbox | 17 circle, 1.5 `mute` border. Done: filled, name struck through and muted |
| Priority dot | 7 circle |
| Text field | 37 high, 1px `line` border, radius 9 |
| Segmented control | `soft` track with 3 padding, 31 high segments, selected segment in `bg` |
| Switch | 40 x 24, 18 white knob. On: `accent`. Off: `mute` |
| Stepper | A value between a "−" and a "+" button, 28 square, `soft` fill |
| Pager | A name between two arrows, for months and weeks. An arrow that cannot go further is dimmed. |

### Widgets

| Component | Spec |
|---|---|
| To-do row | At least 50 high. Ring, title, optional note, due text and priority on the right. Click opens the row, the ring completes, right click opens the menu. |
| Context menu | 180 wide, radius 10, choices 34 high. Opens at the click, kept inside the panel. A click outside closes it. |
| Confirm dialog | 360 wide, radius 14, 24 padding, over a dimming layer. Cancel and one or two answers. Delete answers are `danger`. |
| Undo bar | `soft` fill, message left, Undo right, over the panel's bottom edge. It does not pass clicks through. |
| Notice bar | The same fill, a short message such as "Can't reopen it, the next one has changed", and no button. It shows for 4 seconds. When the undo bar shows too, the notice stacks above it. |
| Month calendar | 7 columns of 30 square days, month arrows, "No date" (to-dos only) and "Today". Days that cannot be picked are dimmed. Today has an `accent` border, the chosen day an `accent` fill. |
| Clock | 200 face. Outer ring 0 to 11 and inner ring 12 to 23 for hours, fives for minutes. Drag the hand to the hour, release, and it moves to the minutes. Times out of reach are dimmed and not taken. "No time" (to-dos only) and Cancel. |
| Tray item | 8 `accent` dot plus minutes ("42m"), "Paused", or "Ember" when idle |

### Stats

| Component | Spec |
|---|---|
| History calendar | 34 high days. The number and a 20 x 3 bar are centred together. Bar levels: none, under 1h (`bar-secondary`), under 3h 30m, then `heat-3`. The chosen day is filled, today is soft, future days are grey. |
| Week bars | Rounded top corners, 14 wide. |
| Time-of-day chart | The peak hour in `accent`, the others in `bar-secondary`. |
| Heatmap | 18 weeks, Monday first, "Less / More" key. Three levels. |

### Pickers

The date and time fields in the edit forms are a 37 high box with a 1px `line` border. A
click opens the calendar or the clock under it. The time popup opens to the left in the
right-hand column so it stays in the panel. Opening one closes the other. An end time before
the start shows a small "+1" beside it.

## Screens

The panel has three tabs: **Home**, **Stats** and **Settings**. Light on the left, dark on
the right.

| Screen | Light | Dark |
|---|---|---|
| **Home**<br>Current task, timer and today's to-dos. The arrows page to Tomorrow, This week and Later. | <img src="images/screenshots/today-light.png" width="210"> | <img src="images/screenshots/today-dark.png" width="210"> |
| **Upcoming**<br>The next page of Home. | <img src="images/screenshots/upcoming-light.png" width="210"> | <img src="images/screenshots/upcoming-dark.png" width="210"> |
| **Edit to-do**<br>Name, date, time, priority, repeat, push back and delete. | <img src="images/screenshots/edit-task-light.png" width="210"> | <img src="images/screenshots/edit-task-dark.png" width="210"> |
| **Edit time**<br>Correct or add a tracked time. An end before the start is the next day. | <img src="images/screenshots/edit-time-light.png" width="210"> | <img src="images/screenshots/edit-time-dark.png" width="210"> |
| **Stats: History**<br>A month calendar with a bar under each day, and the tasks of the chosen day. | <img src="images/screenshots/history-light.png" width="210"> | <img src="images/screenshots/history-dark.png" width="210"> |
| **Stats: Week**<br>Hours each day and the top tasks. Tap a bar to see that day. | <img src="images/screenshots/week-light.png" width="210"> | <img src="images/screenshots/week-dark.png" width="210"> |
| **Stats: Trends**<br>Monthly headline, tasks done, hours tracked, active days, busiest hours and the heatmap. | <img src="images/screenshots/trends-light.png" width="210"> | <img src="images/screenshots/trends-dark.png" width="210"> |
| **Settings**<br>Shortcut, interface size, theme, behavior (open at login, pause when asleep), active hours, reminders, export, delete. | <img src="images/screenshots/settings-light.png" width="210"> | <img src="images/screenshots/settings-dark.png" width="210"> |
| **Context menu**<br>Right click on a to-do. | <img src="images/screenshots/menu-light.png" width="210"> | <img src="images/screenshots/menu-dark.png" width="210"> |
| **Delete dialog**<br>Asks before every delete. | <img src="images/screenshots/delete-light.png" width="210"> | <img src="images/screenshots/delete-dark.png" width="210"> |
| **Launcher**<br>Type a task name and press Enter to start its timer. | <img src="images/screenshots/launcher-light.png" width="210"> | <img src="images/screenshots/launcher-dark.png" width="210"> |
| **Launcher, to-do**<br>A date, time or repeat adds a to-do, and the row shows what it found. | <img src="images/screenshots/launcher-todo-light.png" width="210"> | <img src="images/screenshots/launcher-todo-dark.png" width="210"> |
| **Commands**<br>`/` lists the commands. | <img src="images/screenshots/commands-light.png" width="210"> | <img src="images/screenshots/commands-dark.png" width="210"> |
| **Welcome 1: Hello**<br>First run. The Ember mark, what Ember does, and Get started. | <img src="images/screenshots/welcome-light.png" width="210"> | <img src="images/screenshots/welcome-dark.png" width="210"> |
| **Welcome 2: Shortcut**<br>The launcher shortcut and a picture of the launcher. Clicking the shortcut records a new one. | <img src="images/screenshots/welcome-shortcut-light.png" width="210"> | <img src="images/screenshots/welcome-shortcut-dark.png" width="210"> |
| **Welcome 3: Plain words**<br>A box to try plain words in. The card shows how Ember reads what is typed, and the examples fill the box. | <img src="images/screenshots/welcome-words-light.png" width="210"> | <img src="images/screenshots/welcome-words-dark.png" width="210"> |
| **Welcome 4: Make it yours**<br>Theme, notifications, open at login and pause when asleep. | <img src="images/screenshots/welcome-yours-light.png" width="210"> | <img src="images/screenshots/welcome-yours-dark.png" width="210"> |
| **Welcome 5: All set**<br>What was chosen, and Start tracking. Skip setup leaves from any step after the first. | <img src="images/screenshots/welcome-set-light.png" width="210"> | <img src="images/screenshots/welcome-set-dark.png" width="210"> |
| **Empty Home**<br>Nothing planned. | <img src="images/screenshots/empty-today-light.png" width="210"> | <img src="images/screenshots/empty-today-dark.png" width="210"> |
| **Empty Stats**<br>No hours yet. | <img src="images/screenshots/empty-stats-light.png" width="210"> | <img src="images/screenshots/empty-stats-dark.png" width="210"> |

## Behavior

- **Launcher:** the hotkey (default Super+Alt+Enter) opens it. It closes when the user is
  done, or when another window is clicked.
- **Plain words:** the launcher's first row reads what is typed. Plain text starts a task
  ("Start “write report”"). Text with a date, a time or a repeat adds a to-do instead ("Add
  to-do “call mum”"), and the row shows the date, time and repeat it found on its right, so a
  wrong reading is seen before Enter. Enter on a to-do does not start a timer.
- **Completing:** Tab fills in the selected row, or the first suggestion when the row that
  starts what is typed is selected. Commands and to-dos complete too.
- **Stopping the timer:** the button switches to play and the tray shows "Paused". The
  running state is carried by the button and the live clock, with no status label.
- **Deleting:** every delete asks "are you sure" in a confirm dialog. Deleting a to-do then
  offers Undo for a few seconds. A repeating to-do asks whether to delete this one or all
  repeats.
- **Editing time:** the end is the next time that clock time comes round after the start,
  like an alarm, so 23:00 to 01:00 is an overnight task. An end equal to the start is an
  error. A to-do cannot be dated in the past, and tracked time cannot be in the future.
- **Quitting:** quitting from the tray or by logging out or shutting down ends
  the running task cleanly. A task cut short by a crash, or by a sleep of more than 2
  minutes, ends at the last moment Ember was running. A notification then asks "Add the
  time" to the task, or "Start again" from now. A click on it opens Home. A shorter sleep
  does not end the task.
- **Closing:** Escape closes a menu or dialog first, then the panel or launcher. When the
  user is done, focus returns to the app they were in.
- **First run:** the Welcome steps show once. Start tracking and Skip setup end them. Until then the launcher shortcut does nothing.
- **Trends headline:** always encouraging ("December is going well", "November was a good month").
- **Trends numbers:** tasks done, hours tracked, active days. No streak count, on purpose.

## Notes for building in GPUI

- The tokens are defined once per theme in `theme.rs`. Settings offers System, Light and Dark.
- Albert Sans digits have different widths and the font has no tabular figures, so times and
  durations are right-aligned. Nanum Myeongjo digits are equal width, so the timer does not shift.
- The launcher shortcut is editable in Settings, because other apps commonly claim shortcuts.
