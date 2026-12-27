# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the version
numbers follow [Semantic Versioning](https://semver.org/). The release workflow publishes the
section of a version as its release notes.

## [0.2.0] - not released yet

### Added

- Week view: a card for each day and one for the targets of the week.
- Month view: a calendar with the tasks of each day, and the targets of the month beside it.
- Targets for a week or a month. Drag one onto a day when you take it up, or use "Move to…" in its
  menu. The task keeps a note of where it came from, and can go back to a whole week or month.
- Targets are shown on the pages below their own as well: those of the week and the month on each
  day, and those of the month in the week. They can be ticked there. Once done, a target is only
  shown on the day it was done.
- Daily targets: with "Every day" on, a target is ticked anew on each day of its week or month, such
  as ten push-ups a day. It shows on how many days it was ticked so far.
- The calendar that opens from the date of a task takes several dates as well, such as the 1st to the
  19th: drag across them, and click to add or take out others. The task is then for those dates.
- Home page: the time, the next three tasks of today, and how far the day and the targets are. A
  chart shows how much there is on each day of this week, and how much of it is done. Click a bar to
  open its day.
- The sidebar can be hidden, with the button at its top or `Ctrl+B`. It stays that way the next time.
- The + button opens a form for everything about a new task: today, tomorrow, this week, this month
  or any date, whether it is important, and a note. Typing a title and pressing `Enter` still adds
  a task without it. A task that goes to another page is confirmed with a message that can undo it.
- A setting for the page YuList opens with.
- Shortcuts for the home page (`Ctrl+0`), the week (`Ctrl+2`), the month (`Ctrl+3`) and the form for
  a new task (`Ctrl+Shift+N`).
  `Alt+Left` and `Alt+Right` now go to the week or month before and after as well.

### Changed

- A new look: a window of tinted glass without the frame of Windows, rounded pages and cards, and a
  field for new tasks at the top of every page. The sidebar shows the days of the week.
- The colour you choose is that of the whole window now: the glass, the pages, the sky of the home
  page and the text, not only the buttons. Blue is the first one. If you have used YuList before, it
  keeps the colour you have.
- Bars show how much is done on the day, week and month pages. Today stands out in the week and in
  the month.
- The smallest window is 760 x 520 now.

### Fixed

- After a message had gone while a menu, a calendar or a list was open, the keyboard did nothing
  until the next click.

## [0.1.0] - 2026-12-27

First version.

### Added

- Day view: add, edit, mark as done, mark as important, delete and reorder tasks, with a note for
  each task, and move a task to another date.
- Undo for the last change. A deletion shows an "Undo" button for 6 seconds.
- Settings: language, first day of the week, the hour a new day starts, open when Windows starts,
  keep on top, theme, accent colour, text size, list density, animations, place of new tasks, and
  moving or hiding done tasks.
- A backup once a day (the last 7 are kept) and before all tasks are replaced or deleted, with
  restore from the settings.
- Export to and import from a JSON file.
- A recovery screen for a damaged or missing task file.
- English and Indonesian.
- Keyboard shortcuts for adding, opening the day view, moving between days, marking, deleting and
  undoing.
