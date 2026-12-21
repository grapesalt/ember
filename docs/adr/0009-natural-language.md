# 9. Natural language

Status: accepted

## Context

Ember can start a task and add a to-do in the same text box, no need for a seperate command. A person who types `call mum tomorrow at 5pm` means a to-do for tomorrow, not a task called "call mum tomorrow at 5pm". The box has to tell the two apart without a command or a form, and it has to be wrong rarely and harmlessly. The design document rules out large language models: the app stays small and fast, works offline, and behaves the same every time.

The core takes a title, a due date, a due time and a repeat, and nothing else. Its repeat is every so many days, or every so many months on one day of the month.

## Decision

**The parser is a module of the application, `parser`.** It uses the core only for its `Date`, `Time` and `Repeat` types, so what it returns goes straight to `create_todo`. It touches no storage and no clock: `parse` takes the current local date and time as an argument, so it is tested with a fixed one.

**`logos` splits the text, and a short set of rules reads the pieces.** The tokens are numbers, words, `:`, `-` and anything else. Rules look at the tokens in order and recognize a repeat, a time or a date starting at each one. They are plain functions, not a grammar, because the phrases are few.

**It never fails.** What is not recognized stays in the title, in order, with the recognized words taken out. The first date, the first time and the first repeat are used, and later ones of the same kind stay in the title.

**Recognizing anything makes it a to-do.** If the text holds a date, a time or a repeat, and some title is left, it is a to-do. Otherwise it is the name of a task. The launcher's first row says which, and shows the date and repeat it found, so a wrong reading is seen before Enter.

**The phrases are:**

- Days: `today`, `tomorrow`, a weekday, `next friday`, `in 3 days`, `in 2 weeks`, `in a month`, `next week`, `next month`, `next year`. `next week` is the same day a week from now, not the coming Monday.
- Dates: `on the 15th`, `jan 5`, `5th of january`, `2026-01-05`. `on` and `by` may come first.
- Times: `5pm`, `5:30 pm`, `17:00`, `at noon`, `at midnight`.
- Repeats: `daily`, `weekly`, `monthly`, `yearly`, `every 3 days`, `every other week`, `every month`, `every monday`, `every 15th`.

**Dates and times that are left out are filled in.** A time with no date is the next time it comes round: today, or tomorrow if it has passed. A repeat with no date starts on its first day. A weekday is the next one after today, so `friday` on a Friday is a week away, and `today` is how to say the same day.

**A bare hour after `at` is whichever of am and pm comes next.** `at 5` at 10:00 is 17:00, and at 22:00 it is 05:00 tomorrow. Without `at`, a bare number is never a time, so `call 5 people` stays a task.

**Weekdays and months must be spelled out, or be next to a number.** `sat` and `mon` are not weekdays, and `may` or `mar` is a month only when a day number is beside it, so `march on washington` and `read may be` stay tasks.

## Alternatives considered

- **Existing crates for dates in plain English.** Rejected. They were looked at and did not fit what the core takes, in particular repeats.
- **Splitting on spaces and matching words.** Rejected. It breaks on `5:30pm`, on `tomorrow,` and on `2026-01-05`, and the fixes would be a lexer written by hand.
- **A language model.** Rejected, as in the design document.

## Consequences

- Only English, and only the phrases above. Ranges (`from 3 to 5`), times such as `half past five` and priorities are not read.
- The core's repeat has no days of the week, so `every monday` is every 7 days from the next Monday. `every monday and thursday` cannot be stored.
- A rule that reads too much turns a task into a to-do by mistake. The cost is one keystroke, because the preview shows it before Enter, and the to-do can be edited. The rules lean towards leaving words alone.
- The "next am or pm" rule counts from now, even with a date far away. `friday at 5` picks the same hour that `at 5` would today. `5pm` or `5am` is exact.
