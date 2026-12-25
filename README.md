# Work Companion: Windows app (Phase 9 draft)

**To build and try it, read BUILD.md first.**

## Phase 9 (interface and fixes)
Where this section disagrees with an older "never compiled" note below, this section is current.

- **Home screen** now leads with where you stopped, has a thought box (type, press Enter), and shows next steps one open at a time. Settings are grouped.
- **Fixed: sessions leaked across projects.** A session started in one project showed in every project, and checkpoints saved elsewhere were linked to it. Each project now has its own, and running sessions survive a restart.
- **Fixed: times were shown in UTC.** Notes, activity, checkpoints and search results now use your local time.
- **Fixed: the app always opened on a demo project.** It now reopens your last project, and hides demos once you have your own.
- **Fixed: wrong privacy wording** ("nothing is stored in this build", "stored only in this browser tab").
- **Fixed: one compile error** in `main.rs` (edge-trigger thread).
- **Verified:** `cargo check --all-targets` for `x86_64-pc-windows-gnu` (not MSVC, which CI uses) with default features, and `cargo test` on Linux (19 tests).
  The interface was checked in Chrome on Linux. **Not verified:** a Windows build or run, and the `encrypted` feature.

Needs: Windows 10/11 x64, Rust, WebView2, `cargo install tauri-cli --version "^2"`.

    cd src-tauri
    cargo tauri icon path/to/any-1024px.png     # creates icons/ (also used for the tray)
    cargo tauri dev

## What Phase 2 adds (all UNTESTED, written without a Windows toolchain)
- Tray icon: the app runs in the background with no taskbar button (Show sidebar / Quit).
- Start with Windows toggle (tauri-plugin-autostart), under Settings.
- Left-edge trigger on any monitor, with live hover delay, edge width, cooldown and on/off from Settings.
- Alt+W global shortcut.
- Sidebar is shown with SW_SHOWNOACTIVATE and WS_EX_NOACTIVATE so it does not take focus. Focus is granted
  only while you type in a text field, then removed on hide.
- Window detection (EnumWindows): title, app, position, minimized. Read-only, never stored yet.
  Hidden: cloaked/ghost windows, tool windows, this app, apps in "Excluded apps", private-browsing titles
  (title heuristic: InPrivate, Incognito, Private Browsing). "Pause capture" returns nothing.

## Known gaps
- Never compiled or run. Expect small fixes (Tauri API names, FFI types).
- 64-bit only (uses GetWindowLongPtrW). Exclusive full-screen apps may still cover the overlay: needs testing.
- The 420 px wide transparent window can intercept clicks in its empty margin while open.
- Private-window detection is a heuristic, not a guarantee. Exclusions match exe names, e.g. `chrome.exe`.
- Still demo data. SQLite memory and real checkpoints are Phase 3.

## Phase 3 (project memory), also UNTESTED
- SQLite database at `%APPDATA%\app.workcompanion\memory.db` (projects, sessions, checkpoints, notes + FTS5 index). Not encrypted yet.
- In the Windows app you can create real projects, save thoughts, start/end sessions and save checkpoints
  (a checkpoint stores the window list, minus excluded apps and private windows, and your note).
- Search is keyword search (prefix match) per project. Meaning-based search is Phase 4 (below).
- Settings has "Export my data" (copies JSON to the clipboard) and "Delete all memory" (tap twice).
- Real projects never mix with demo projects. Demo ones are labelled "demo".
- Not built yet: editing or deleting single items, retention rules, memory conflict review, restoring real windows (Phase 5).

## Phase 4 (AI features), also UNTESTED
New: `src-tauri/src/ai.rs`. Needs the dependencies `reqwest` and `keyring` (added to Cargo.toml). Your own Gemini API key (from Google AI Studio).
Setup: Settings -> AI features -> turn on "Use AI", paste your key, Save, then "Test connection".

- **Session summaries.** "End session" opens a draft written from the notes and checkpoints you saved during that session.
  You edit it, then save. It is stored as `ai` (unchanged) or `ai-edited` (you changed it), so you can always tell it apart from
  something you typed. If the service fails or you have not saved anything, you simply write it yourself. Ending a session never waits on the AI.
- **Where you stopped + next actions.** One request produces both, cached per project. It only runs again when something new was saved,
  and only when you open the sidebar, switch project or press Refresh. Each fact and each action must cite saved items (shown as "note #12");
  anything citing something that was not sent is dropped. Accept / Postpone / Modify / Dismiss are now saved, dismissed ideas are not
  suggested again, and your edited or accepted actions are never replaced by a refresh. Nothing is created anywhere else.
- **Search by meaning.** Type for instant keyword results. Press Enter (or "Search by meaning") to have the AI add related terms, pull
  candidates from the local index, and re-rank them, with a one-line reason per result. If the AI step fails you get keyword results and a note.
  There is no vector database; if you later want offline search, swap in local embeddings behind `ai_search`.

### What leaves your PC (only when AI is on)
- Text you saved: thoughts, session intents and summaries, checkpoint notes, project name, and your search question.
- Window titles and app names only if "Include window titles" is on (off by default). Excluded apps and private windows were already left out when the checkpoint was saved.
- Nothing is sent for a project with nothing saved, and nothing for demo projects.
- Your key is kept in Windows Credential Manager, never in the database, the page, or "Export my data". "Delete all memory" does not remove the key or the AI settings; use "Remove key".
- Saved text is passed to the model as data, with instructions to ignore any commands inside it. Output is only ever shown to you; the AI cannot open files or run anything.

### Known gaps (Phase 4)
- Never compiled or run against the real service. Expect small fixes (reqwest/keyring API details, model names).
- Existing databases are upgraded automatically on first launch (`PRAGMA user_version`). Back up `memory.db` before the first run if it holds anything you care about.
- Models default to `gemini-3.5-flash-lite`; the list in Settings is short. Any model name is accepted by the backend.
- Usage is now visible under Settings -> Your data -> AI activity (Phase 6). A briefing is one request of a few thousand input tokens; a meaning search is two requests.
- Demo projects do not use AI.

## Phase 5 (restore a workspace), also UNTESTED
New: `src-tauri/src/restore.rs`, plus primitives in `win.rs`. "Continue working" now acts on real windows for your own projects (demo projects still simulate).

**What it does.** Opening the sheet only *previews*: each saved window is matched to a window that is open right now (same app, then same or
similar title, one-to-one, so two Chrome windows are never both matched to one saved window). Restore selected then moves and resizes the
ticked windows back, clamped onto a monitor that exists today (a missing second monitor maps to the nearest one), and restores their
front-to-back order. Every restore can be undone ("Undo layout"). Windows that were minimized when saved are left alone.

**Starting apps (off by default).** Settings -> Restoring workspaces -> "Allow starting apps". Even then, an app that is not running is never
ticked for you. Only the app itself is started: no arguments, no shell, never a file. The saved path must still exist and its file name must
match the app. Shells, script hosts, installers and Windows shell hosts (cmd, PowerShell, wscript, mshta, explorer and similar) are never started.

**What it cannot do.** Reopen files, folders, browser tabs, or terminal directories: a checkpoint only holds window titles, not documents or URLs.
After starting an app you open your file yourself.

**What it never does.** Close a window, send keys or text to one, or touch unsaved work. The page never sends window handles or actions:
the backend re-reads the desktop, re-plans and decides itself. Excluded apps are never moved, and nothing runs while Pause capture is on.

**Data change.** New checkpoints also store each app's full path (e.g. `C:\Users\you\...\Code.exe`) and whether the window was maximized.
It stays on this PC, is included in "Export my data", and is never sent to the AI (Phase 4 only sends the app file name and, if you opt in, the title).
Older checkpoints can still be arranged but cannot start apps.

### Known gaps (Phase 5)
- Never compiled or run on Windows. Run `cargo test` first: `restore.rs` has unit tests for the matching and the start-app safety rules.
- Windows will not let this app move windows of programs running as administrator; those show as failed with that explanation.
- Windows on another virtual desktop are not visible to the matcher, so they appear as not running.
- Windows does not let a background app force focus, so restored windows are placed and stacked but none is forced to be the active one.
- Coordinates assume the app is per-monitor DPI aware (Tauri's default). Mixed-DPI multi-monitor setups need real-world testing.
- Only the first 25 windows of a checkpoint are shown and restored.
- Stores/UWP apps share one host process (ApplicationFrameHost.exe): they can be arranged by title but never started from here.

## Phase 6 (your data), also UNTESTED
New: `src-tauri/src/data.rs`; changes in `db.rs` and `ai.rs`. Settings -> Your data, and a "Manage" link under each of your projects.

**Deleting really deletes.** Before this phase, "Delete all memory" only marked rows as free: the text (notes, window titles, app paths with your
Windows username) stayed readable inside `memory.db` and its `-wal` file. Now the database runs with `secure_delete` (freed content is overwritten),
and every delete also merges the search index, empties the write-ahead log and compacts the file. On first launch of this version it does that once
for everything you deleted in earlier phases. This was checked against a real SQLite file: before, a deleted marker string was found in the files;
after, it is not. Limits: it cannot reach copies kept inside an SSD, Windows File History or shadow copies, backups, or files you exported.

**Manage memory.** Per project: browse notes, sessions and checkpoints, filter by kind, page through, edit a note, delete one item (tap twice),
or delete the whole project. Deleting an item also drops the AI's cached briefing and unreviewed suggestions for that project, so nothing derived
from it lingers. Suggestions you accepted, postponed or edited stay.

**Retention.** "Forget old window lists": after 7, 30 or 90 days (default: keep forever), older checkpoints forget which windows were open but keep
their note and time. Window titles and app paths are the most sensitive thing stored. Each project's newest checkpoint is always kept so
"Continue working" still has something to restore. Runs 30 seconds after start and every 6 hours, and immediately when you change it.

**AI activity.** Every request sent to the AI service is logged with feature, model, number of saved items, characters sent, whether window titles were
included and token counts, plus this month's totals. Failed attempts are logged too. It holds counts only, never the text, and not which project.
Kept to the newest 300 entries; "Clear log" empties it.

### Still not done (on purpose)
- **Encryption at rest** arrived in Phase 7 (below). It is opt-in and needs a special build, so the default build is still unencrypted.
- Never compiled. Retention and the manager use SQLite's JSON functions (built into the bundled SQLite).
- The AI log keeps the times and counts of past requests until you press "Clear log". "Delete all memory" does not clear it, and it never held any text.

## Phase 7 (encryption at rest, opt-in), UNTESTED
New: `src-tauri/src/enc.rs`; `db.rs`, `main.rs`, `win.rs` and `Cargo.toml` changed. Settings -> Encryption.

**What it does.** Encrypts the whole `memory.db` (notes, sessions, checkpoints, window titles, app paths, AI log and the search index) with SQLCipher
(AES-256) using a random 256-bit key. The key is stored in Windows Credential Manager, bound to your Windows account, so there is no password to type.

**Build it.** Encryption needs SQLCipher, which needs OpenSSL at build time, so it is an opt-in Cargo feature and the default build is unchanged:

    cargo tauri build --features encrypted

`encrypted` enables `rusqlite/bundled-sqlcipher-vendored-openssl`, which compiles OpenSSL from source and needs Strawberry Perl and NASM on PATH.
If you would rather use a prebuilt OpenSSL, change the feature to `rusqlite/bundled-sqlcipher` and point `OPENSSL_DIR` at a vcpkg OpenSSL.
I could not verify either route here. If it fails to build, use the default build: everything else works and Settings says "Not available in this build".
A plain build can never encrypt by accident: it checks `PRAGMA cipher_version` (plain SQLite would silently ignore a key) and judges whether the file is
encrypted from its header, not from a setting.

**Turning it on is built so it cannot lose your data.**
1. A full encrypted *copy* is written to `memory.db.new`; the original is only read.
2. Every table and the search index are counted against the original, the copy is integrity-checked, and it is re-opened with the key.
3. Only then are the files swapped. The original stays as `memory.plain.bak` until you erase it (Settings shows a warning while it exists: until then
   the encryption does not protect you).
4. Any failure puts the original back and securely erases the temporary file. If the app is killed mid-switch, the next start completes or undoes it
   instead of creating an empty database. If the file is encrypted and no key is found, the app stops with a message and does not touch it.

**Recovery key.** Shown once after encrypting, and again under "Show recovery key". If Credential Manager ever loses the key (new Windows profile,
reinstall, another PC), set the environment variable `WORKCOMPANION_DB_KEY` to it and start the app: it opens the file and puts the key back.
Without the key the data cannot be recovered by anyone, including me.

**Turn off** converts back to a plain file and keeps the encrypted one as `memory.enc.bak` (with its key) until you erase the backups.

### What it protects, and what it does not
- Protects against: a stolen or copied disk, the file in a backup or cloud-sync folder, another Windows account, someone browsing your files.
- Does NOT protect against: malware or another program running as you (it can read Credential Manager too), someone using your unlocked session,
  the page file or hibernation file, "Export my data" (which writes plain JSON on purpose), or text sent to the AI service when you use AI features.
- Erasing a backup overwrites it with zeros before deleting. That cannot reach copies kept inside an SSD, Windows File History or shadow copies.

### Tested vs not (Phase 7)
- Tested here with plain SQLite: the copy, count check, integrity check, column differences, the swap, every failure path, interrupted-switch recovery,
  paths with apostrophes, and header detection (27 checks), plus the interface (28 checks).
- NOT tested: the cipher itself (no SQLCipher was available), the Windows file renames under real locking, Credential Manager, and the Rust never compiled.
  Run `cargo test` (enc.rs has tests for header detection, key validation, quoting, interrupted-switch recovery and secure erase), and try
  encrypting a copy of your data first.

## Phase 8 (make it buildable and shippable)
No new features. This phase fixes what would have stopped the very first build and adds a way to find out whether the Rust compiles without needing a Rust setup.

- **Icons (`src-tauri/icons/`).** The project had none. On Windows `tauri-build` needs `icons/icon.ico`, and the tray code does
  `default_window_icon().unwrap()`, so the first build would have failed and, if it had built, panicked at start-up. Added a simple sidebar-on-blue icon
  (`.ico` with 16 to 256 px, plus PNGs) and listed them in `tauri.conf.json`. Replace them with your own artwork any time.
- **No more request to Google at start-up.** The page linked Google Fonts, so every launch contacted Google and the sidebar looked different offline.
  Removed; the existing font stack (Segoe UI / system) is used. The app now makes no network request of its own except the AI calls you turn on.
- **Installer settings.** Version synced to 0.8.0 (it said 0.1.0 in the installer and 0.5.0 in Cargo), per-user install (no administrator prompt),
  WebView2 bootstrapper, publisher and description.
- **`tests/`.** All the checks used in Phases 3 to 7 now live in the repository with a single runner: `python tests/run_all.py`
  (about 190 checks; needs only Node and Python). The runner was verified to fail when bugs are reintroduced.
- **CI (`.github/workflows/build.yml`).** On every push: the checks above on Linux; `cargo test` on Windows; an installer artifact; and an experimental
  encrypted build that runs new cipher tests in `enc.rs` (wrong key refused, nothing readable in the file, round trip, the file swap under Windows locking).
- **`BUILD.md`.** A plain-language guide with a first-run checklist.

### Not done in this phase
- **The webview's Content-Security-Policy is still `null`.** A strict one is better, but it cannot be tested without a running build, and a wrong policy
  makes the sidebar blank. Tighten it after the first working build. The app has no remote content and escapes all saved text before showing it.
- **Code signing.** The installer is unsigned, so Windows SmartScreen will warn on first run ("More info", then "Run anyway"). Signing needs a certificate.
- **No `Cargo.lock` yet.** Commit the one your first build creates.
- **No auto-update, and no second-instance guard** (starting the app twice gives two tray icons sharing one database).
