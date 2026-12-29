# Work Companion

**Pick up your work where you left off.**

Work Companion is a sidebar for Windows that remembers what you were doing in each project. Save thoughts, track focus sessions, save checkpoints of your open windows, and come back later without rebuilding the picture in your head. Optional AI features use Google Gemini with your own API key.

> **Project status: early version.** The interface and data logic have automated tests, but the app has had little or no real-world testing on Windows. Expect bugs, and keep copies of anything important.

## Screenshots

| Home | AI settings |
|:---:|:---:|
| <img src="docs/home.png" alt="Sidebar showing where you stopped and next steps" width="300"> | <img src="docs/gemini.png" alt="Gemini AI settings" width="300"> |

*Taken from the interface in a test browser, using demo data and a simulated API key.*

## Contents
- [Screenshots](#screenshots)
- [Features](#features)
- [Requirements](#requirements)
- [Install](#install)
- [How to open Work Companion](#how-to-open-work-companion)
- [Quick start](#quick-start)
- [Setting up AI](#setting-up-ai)
- [Privacy and your data](#privacy-and-your-data)
- [Encryption](#encryption)
- [Build from source](#build-from-source)
- [Project structure](#project-structure)
- [Troubleshooting](#troubleshooting)
- [Known limits](#known-limits)
- [Contributing](#contributing)

## Features

| Feature | What it does |
|---|---|
| Sidebar | Opens from the left edge of the screen or with **Alt+W**, and lives in the system tray |
| Projects | Keeps notes, sessions and checkpoints separate for each project |
| Where you stopped | Shows your latest progress when you return |
| Thoughts | Type a note and press Enter |
| Focus sessions | Record what you set out to do and how it went |
| Checkpoints | Save which windows are open, with a note |
| Restore workspace | Previews and moves open windows back to their saved positions, with undo |
| Search | Keyword search, plus optional search by meaning |
| AI briefing | Summarizes where you stopped and suggests next steps |
| Manage memory | Edit or delete saved items, and set how long window lists are kept |

Demo projects show how the app looks. They don't use AI, and they're hidden once you create your own.

## Requirements
- Windows 10 or 11, 64-bit
- Microsoft WebView2 (included with Windows 11)
- For AI features only: an internet connection and a Gemini API key

## Install
1. Open this repository's **Releases** page.
2. Download the `.exe` under **Assets**.
3. Run it. Administrator rights are not needed.

The installer is not code-signed, so Windows SmartScreen may warn you. Only continue (**More info → Run anyway**) if you downloaded it from this repository and trust it.

## How to open Work Companion
After you start the app, it runs in the background, so there is no normal window or taskbar button. Open the sidebar in any of these ways:

- **From the tray:** click the **^** arrow near the clock on the Windows taskbar, right-click the Work Companion icon, then choose **Show sidebar**.
- **Keyboard:** press **Alt+W**.
- **Mouse:** move the pointer to the left edge of the screen.

If there is no icon, start **Work Companion** from the Start menu.

## Quick start
1. Move your mouse to the left edge of the screen, or press **Alt+W**.
2. Create a project from the project name at the top.
3. Save a thought about what you're working on.
4. Start a session and write your goal.
5. Save a checkpoint before you stop.
6. Next time, read **Where you stopped** and choose **Continue working**.

### Restoring windows
**Continue working** first shows a preview. Only the windows you tick are moved, and **Undo layout** reverses it. It does not reopen files or browser tabs. Starting closed apps is off by default and can be enabled in Settings.

## Setting up AI
AI is **off** until you turn it on.

1. Create a key in [Google AI Studio](https://aistudio.google.com/apikey).
2. In the app, open **Settings → AI features** and turn on **Use AI**.
3. Paste the key and press **Save**.
4. Press **Test connection**.

| Model | Choose it for |
|---|---|
| `gemini-3.5-flash-lite` (default) | Faster responses |
| `gemini-3.8-flash` | More careful answers |

Google sets the prices and usage limits for your key. Never put your key in the code, an issue or a screenshot.

## Privacy and your data

**Where it's stored:** `%APPDATA%\app.workcompanion\memory.db` on your PC. The API key is kept separately in Windows Credential Manager.

**What is sent to Google when AI is on:**
- Your thoughts, session goals and summaries, and checkpoint notes
- The project name and your search question
- App names and window titles, only if **Include window titles** is on

On Gemini's free tier, Google may use what you send to improve its products, and people may review it. Don't use a free-tier key with confidential material.

**Your controls:**
- Exclude apps, or pause window capture.
- Private-browsing windows are filtered by their titles. This is a best effort, not a guarantee.
- Export your data (the export is unencrypted).
- Delete single items, whole projects or all memory. Backups and copies made elsewhere are not affected.
- Use **Remove key** to delete your API key.

## Encryption
The standard installer does **not** encrypt your database. An experimental build can encrypt it with SQLCipher:

    cargo tauri build --features encrypted

It needs Strawberry Perl and NASM. If you enable encryption, save the recovery key somewhere safe: without it, lost data cannot be recovered. Encryption does not protect against software running under your own Windows account.

## Build from source

### With GitHub Actions
Push to GitHub, open the **Actions** tab, and wait for the **build** workflow. Download the `work-companion-installer` artifact. The `encrypted` job is experimental and may fail.

### On your PC
Install Visual Studio Build Tools (**Desktop development with C++**), Rust and WebView2. Then run:

    cargo install tauri-cli --version "^2" --locked
    cd src-tauri
    cargo test
    cargo tauri dev      # run the app
    cargo tauri build    # create the installer

The installer appears in `src-tauri/target/release/bundle/nsis/`.

### Run the tests
Needs Node and Python:

    python tests/run_all.py

These tests use a mocked backend. They don't call Gemini or prove the Windows app works. See `BUILD.md` for a first-run checklist.

## Project structure

    src/index.html        Interface
    src-tauri/src/
      main.rs             App start, tray, shortcut, edge trigger
      db.rs               Projects, notes, sessions, search
      ai.rs               Gemini requests
      restore.rs          Workspace restore
      data.rs             Memory management and retention
      enc.rs              Optional encryption
      win.rs              Windows window functions
    tests/                Automated checks
    .github/workflows/    Build and test automation

Built with [Tauri 2](https://tauri.app), Rust, SQLite, and HTML, CSS and JavaScript.

## Troubleshooting

| Problem | What to try |
|---|---|
| Sidebar doesn't appear | Press **Alt+W** and check the tray icon |
| API key rejected | Create or copy the key again, then save it |
| Rate or quota limit | Wait, or check your limits in Google AI Studio |
| Model not found | Pick the other model in Settings |
| `link.exe` build error | Install Visual Studio Build Tools |
| A window won't restore | It may be running as administrator or be on another virtual desktop |

## Known limits
- Windows only.
- No automatic updates.
- Starting the app twice can create two tray icons.
- Only the first 25 windows of a checkpoint are restored.
- Exclusive full-screen apps may cover the sidebar.

## Contributing
Bug reports and pull requests are welcome. Include your Windows version, the steps to reproduce the problem and the error message. Remove API keys and personal information first. Run the tests before opening a pull request.
