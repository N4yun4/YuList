# YuList

[Bahasa Indonesia](README.id.md)

A small to-do app for Windows, written in Rust with [Slint](https://slint.dev/). It needs no
account and never connects to the internet. Your tasks stay in a file on your computer.

![The home page in the light theme](docs/images/home-en.png)

| Week | Month |
|---|---|
| ![The week view](docs/images/week-en.png) | ![The month view](docs/images/month-en.png) |
| **Day, dark theme** | **Settings** |
| ![The day view in the dark theme](docs/images/day-en.png) | ![The appearance settings](docs/images/settings-en.png) |

Six colours, each for the whole window, in a light and a dark theme:

![The home page in all six colours](docs/images/colours.png)

The + button opens the form for a new task:

![The form for a new task](docs/images/form-en.png)

## What it does

- **Home.** The time, the next tasks of today, a chart of this week, and how far the day, the week
  and the month are.
- **Week and month.** The tasks of every day at a glance, and targets that belong to the week or
  month as a whole. Drag a target onto a day when you take it up.
- **Targets on each day.** Targets of the week and the month are also shown on their days, where you
  can tick them. Turn on "Every day" for a target such as "10 push-ups": it is then ticked anew on
  each day, and shows how many days you have kept it up. In the calendar behind its date, drag across
  the days it is for, such as only the 1st to the 19th.
- **Day view.** The tasks of one day and how many are done. Add, edit, mark as done, mark as
  important, delete and reorder them, give them a note, or move them to another date.
- **New tasks.** Type a title in the field at the top and press `Enter`. The + button beside it, or
  `Ctrl+Shift+N`, opens a form for the date, the week or the month, a note, and whether it matters.
- **Room.** Hide the sidebar with its button or `Ctrl+B`.
- **Undo.** The last change can be taken back with `Ctrl+Z`. A deleted task also shows an "Undo"
  button for 6 seconds.
- **Settings.** Theme, one of six colours for the whole window, text size, list density, animations,
  first day of the week, the hour a new day starts, open when Windows starts, keep on top, and how done tasks are shown.
- **Backups.** One a day (the last 7 are kept) and one before all tasks are replaced or deleted.
  Each can be restored from the settings. If the task file is damaged or missing, the app offers
  the latest backup. A damaged file is never deleted.
- **Export and import** as a JSON file.
- **Keyboard.** Every task action works without a mouse. The shortcuts are listed in
  Settings > Shortcuts.
- **Languages:** English and Indonesian. At first YuList follows the language of Windows, and
  uses English if it does not have it. You can change it in the settings.

## Planned

Repeating and unfinished tasks, a summary, search, quick add and more
languages. None of these exist yet. The full plan is in [docs/02-PRD.md](docs/02-PRD.md) (in
Indonesian).

## Download

YuList runs on 64-bit Windows 11. It is a single exe without an installer.

Get it from the [Releases page](https://github.com/N4yun4/YuList/releases): download the
`YuList-<version>-windows-x64.exe` of the latest version, put it in any folder and run it. If the
page lists no version, none has been released yet; you can [build it yourself](#build-from-source).

### The SmartScreen warning

The exe is not signed with a code signing certificate, so Windows may show "Windows protected your
PC" when you first run it. That warning means Windows does not know who made the file. It is not
the result of a virus scan, in either direction. If you downloaded the file from the Releases page
above and the checksum matches, choose **More info**, then **Run anyway**. If you would rather not,
build it from source.

### Check the download

Each release has a `SHA256SUMS.txt`. In PowerShell, in the folder of the download:

```powershell
Get-FileHash .\YuList-*-windows-x64.exe | Format-List
```

The hash shown for your version must be the one in `SHA256SUMS.txt`. Upper and lower case do not matter.

## Where your data is

Everything is in `%APPDATA%\YuList\`: the tasks and settings in `yulist.redb`, and the backups in
`backups\`. Settings > Data has a button that opens the folder. Updating means replacing the exe;
the data stays.

To remove YuList, first switch off "Open when Windows starts" if you use it, then delete the exe
and, if you no longer want your tasks, that folder.

## Size and speed

Measured with `tools/measure.ps1` on 28 December 2026: AMD Ryzen 5 8645HS, Windows
11 (build 26300), display scale 100%, 1,000 tasks on one day, window of 1120 x 720, built with the
GNU toolchain. A released exe is built with MSVC, so its numbers can differ somewhat.

| | Measured | Target |
|---|---|---|
| Exe size | 17.5 MB | 20 MB or less |
| Start to first frame, median of 8 | 124 ms | 500 ms or less |
| First start right after building | 603 ms | 500 ms or less |
| Private memory, 25 s after start | 8.0 MB | 40 MB or less |
| Showing another page, with 10,000 tasks | 16 to 20 ms | 50 ms or less |
| CPU while idle | 0.00% of one core | below 0.5% |
| Network connections | 0 | 0 |

The first start of a new exe is slower, most likely because Windows' virus scanner reads it first.

## Build from source

You need a recent stable [Rust](https://rustup.rs/).

With the MSVC toolchain (the default on Windows; it needs the Visual Studio C++ Build Tools):

```powershell
cargo build --release
```

With the GNU toolchain, use the script, which sets up one extra tool that the build needs:

```powershell
powershell -ExecutionPolicy Bypass -File tools/build.ps1 build --release
```

The exe is `target\release\yulist.exe`. Only the MSVC build has the icon and version details in
the exe file itself; the window shows the icon either way.

See [CONTRIBUTING.md](CONTRIBUTING.md) to test the app or add a language, and
[CHANGELOG.md](CHANGELOG.md) for what changed.

## Licence

The licence of YuList is not chosen yet.

The interface is made with [Slint](https://slint.dev/), used under the Slint Royalty-free License.
That licence asks for the attribution shown in Settings > About.
