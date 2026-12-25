# How to build and try Work Companion (Windows 10/11)

The Rust now type-checks for Windows and its 19 unit tests pass on Linux, but nobody has built or run the app on Windows yet, so expect some rough edges the first time.
Pick ONE of these two routes. Route A needs nothing installed.

## Route A: let GitHub build it for you (easiest)
1. Make a free GitHub account, create a **private** repository, and upload everything in this folder (keep the `.github` folder).
2. Open the **Actions** tab. A run called **build** starts by itself.
3. Wait for it (the first run takes roughly 10 to 15 minutes). Then:
   - **All green:** open the run, scroll to **Artifacts**, download `work-companion-installer`, unzip it, run the `.exe` (no administrator needed).
   - **Something red:** click the red step and copy the first error message (the lines starting `error[`). Send it to me and I will fix it.
4. The job named **encrypted** is experimental and is allowed to be red. It is the only job that tests real encryption.

What each job tells you:
| Job | What it proves |
|---|---|
| tests | The interface and the data logic work (about 190 checks, no Rust needed) |
| rust | The Rust compiles on Windows and its own unit tests pass |
| installer | You get a working installer |
| encrypted | SQLCipher builds and really encrypts (experimental) |

## Route B: build on your own PC
Install once: **Visual Studio Build Tools** (workload "Desktop development with C++"), **Rust** from rustup.rs, and (Windows 10 only) the
**WebView2 runtime** (already on Windows 11). Then, in a terminal:

    cd work-companion-app\src-tauri
    cargo test                       # the Rust unit tests
    cargo install tauri-cli --version "^2" --locked
    cargo tauri dev                  # run it
    cargo tauri build                # make the installer: src-tauri\target\release\bundle\nsis\

For encryption add `--features encrypted` (needs Strawberry Perl and NASM as well; see README, Phase 7).

## First run: a 5-minute check (use a throwaway project)
1. A tray icon (blue tile) appears. Move the mouse to the **left edge** of the screen, or press **Alt+W**: the sidebar slides in.
2. Create a project, save a thought, start and end a session, save a checkpoint. Close and reopen the app: it should all still be there.
3. **Continue working**: the preview should list your open windows. Restore one, then press **Undo layout**.
4. **Settings -> Your data -> Manage saved memory**: delete a test note.
5. Optional: Settings -> AI features (needs your own Gemini API key), and Settings -> Encryption (encrypted build only).

## Before you put real data in
Your data lives in `%APPDATA%\app.workcompanion\memory.db`. If you ran an earlier phase, **copy that file somewhere safe first**: this
version upgrades it in place the first time it starts.

## If something goes wrong
| Symptom | Likely cause |
|---|---|
| `icon.ico not found` | the `src-tauri\icons` folder was not uploaded |
| Build errors mentioning `link.exe` | Visual Studio Build Tools are missing |
| The sidebar never appears | press Alt+W; check the tray icon; the window starts hidden on purpose |
| A white or empty window | open the dev console with `cargo tauri dev` and send me the red text |
| "cannot open your memory" box at start | the file is encrypted and the key was not found (README, Phase 7, Recovery key) |

When you send me an error, include: the failing step's name, the first `error[...]` block, and which route you used.
