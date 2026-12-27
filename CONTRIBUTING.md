# Contributing

## Build and test

You need Windows and a recent stable Rust. With the MSVC toolchain, run cargo as usual:

```powershell
cargo build
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --features crash-test --test crash
```

With the GNU toolchain, run cargo through `tools/build.ps1`, which takes the same arguments
(`cargo fmt` works without it):

```powershell
powershell -ExecutionPolicy Bypass -File tools/build.ps1 test
```

The tests use temporary folders, never your real data. Some write values named `YuList-test-...`
under the `Run` and `StartupApproved\Run` registry keys of the current user, and remove them again.

To try the app without touching your own tasks, give it another folder:

```powershell
target\release\yulist.exe --data C:\some\empty\folder
```

For screenshots of every screen and for the size and speed numbers:

```powershell
powershell -ExecutionPolicy Bypass -File tools/build.ps1 build --release --bin yulist --examples
powershell -ExecutionPolicy Bypass -File tools/shots.ps1
powershell -ExecutionPolicy Bypass -File tools/measure.ps1
```

The icon is drawn by `tools/make-icon.ps1`.

## Add a language

The text in the `.slint` files is English. Each other language is one `.po` file.

1. Copy `lang/id/LC_MESSAGES/yulist.po` to `lang/<code>/LC_MESSAGES/yulist.po`, where `<code>` is
   the two-letter language code, such as `de`.
2. Translate every `msgstr`. Keep `{}`, `{0}` and `{n}`. Change `Language` and `Plural-Forms` in
   the header, and give as many `msgstr[...]` lines as the language has plural forms.
3. Add one entry to `LANGS` in `src/app/locale.rs`: the code, the Windows locale name (such as
   `de-DE`, used for dates and day names) and the name of the language in that language. This is
   the only place in the app that lists the languages.
4. Add the name to the list of languages in the test `every_setting_is_saved_and_restored` in
   `tests/ui_settings.rs`.
5. Run the tests. `tests/translations.rs` fails when a string is missing, empty, or has other
   placeholders than the English one.
6. Look for text that is cut off, at the smallest window size too (760 x 520). The shots in
   `tools/shots.json` take a `language` setting.

A language that does not use Latin script may also need another interface font: see `ui_font` in
`src/app/locale.rs`.

## Code

- Code, comments and commit messages are in English.
- The app has no networking code and should stay that way.
- Rust code gives the interface no sentences, only codes; all text is in the `.slint` files.
