# Codex Mini

A lightweight desktop workspace for Codex, designed first for Linux.

Codex Mini is an independent, unofficial client for the separately installed OpenAI Codex CLI.
It is not affiliated with, endorsed by, or sponsored by OpenAI. OpenAI and Codex
are trademarks of their respective owner. Use of the service remains subject to
your OpenAI account terms and usage limits.

- Rust / Cargo
- Iced — MIT
- tiny-skia — BSD-3-Clause
- serde / serde_json — MIT OR Apache-2.0
- libc / windows-sys — MIT OR Apache-2.0
- toml_edit — MIT OR Apache-2.0
- tray-icon — MIT OR Apache-2.0
- zbus — MIT
- sysinfo — MIT
- tokio / open / png — MIT or permissive dependency licenses
- RTK OSS — Apache-2.0
- cargo-about — MIT OR Apache-2.0
- GitHub Actions

## Install

GitHub Releases include a per-user Windows x64 Setup.exe, an Apple Silicon DMG
(drag Codex Mini to Applications), and an amd64 Debian package (install with
`sudo apt install ./codex-mini-<version>-linux-x86_64.deb`). Portable ZIP and
tar.gz downloads remain available. Install the Codex CLI separately.
Installers and portable releases include GPU acceleration, with software
rendering selected by default.

## Build

Rust (pinned in `rust-toolchain.toml`), Python 3.11+, and [Codex CLI](https://github.com/openai/codex). The default build uses software rendering with X11 or Wayland on Linux. No WebView or GPU is required.

Linux / macOS (Apple Silicon):

```sh
./scripts/build.sh
./run.sh --cwd /path/to/project
```

Windows, PowerShell:

```powershell
.\scripts\build.ps1
.\run.ps1 --cwd C:\path\to\project
```

## Use

Install Codex CLI. Mini connects on launch and offers browser sign-in when needed. Pick a project to switch its working folder; project instructions are optional.
Choose the model in a new chat's header and change effort from the composer's sliders button.
The default 900 × 600 window opens in the center of the desktop, fitting within
80% of the monitor on smaller or high-DPI screens. Drag the native title bar to move it.
Drag the navigation divider to adjust its width. Narrow windows and zoomed views
use a dismissible navigation overlay; widening the window restores your preference.
The toolbar identifies the current project and chat, and the status bar shows the
working folder and connection state. New and existing chats share a bottom composer.
Open another project or a new chat while a task is running; each conversation
keeps its own backend connection while working. Idle connections in other projects
close automatically; returning reconnects and restores the chat and draft.
Use the Chat menu or recent chats to return.
Background conversations continue receiving replies, approval requests and notifications.
Toggle Auto-accept beside the composer to accept pending and future command, file change
and permission requests for this connection. Questions still need your answer. Empty or
incomplete previews stay manual: allow the request once or decline it in the app.
Auto-accept skips these requests. It starts off and resets on disconnect.
Use a recent chat's `···` menu to move or delete it. Context compacts automatically at 80% of the reported window.
`Enter` sends. `Shift+Enter` adds a line.
`Ctrl`/`Cmd` + `N` starts a chat, `B` toggles navigation, `L` focuses the composer,
and `,` opens Settings.
Use `Ctrl`/`Cmd` + `+`, `-`, or `0` to enlarge, shrink, or reset the whole interface.
Zoom is also in Settings and the chat menu, and is remembered across restarts.
Closing the window keeps work running; reopen it from the system tray (macOS: menu bar).
Launching Mini again brings the existing window forward instead of starting another backend.
Use the chat header's `···` → Quit to stop it. Follow-up questions also send a system notification,
even when another request is pending or Auto-accept is on.
Task notifications can be switched off under Settings → Notifications.
Enable GPU acceleration under Settings → General, then quit and reopen Mini.
Settings: English / Korean. Light / dark.

Folded command logs, Markdown replies, on-demand history, a task queue (one concurrent task by default), and on-demand process resource diagnostics.

[Usage](docs/USAGE.md) · [Builds and releases](docs/BUILD.md) · [Licenses](THIRD_PARTY_NOTICES.md)
[Desktop design](DESIGN.md)
