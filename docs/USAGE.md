# codex-mini

A lightweight desktop workspace for Codex, designed first for Linux.
Rust. Iced. Linux, Windows, macOS Apple Silicon.

Projects, chat history, streaming replies, approvals. English / Korean UI.
Uses your installed Codex CLI and its existing login.

Codex Mini is an independent, unofficial client, not affiliated with or endorsed by
OpenAI. OpenAI and Codex names identify the external service, not Codex Mini's publisher.
Settings and usage records continue to use the existing `codex-mini` settings folder.

## Release archives

Linux: run `./codex-mini`. Windows: open `codex-mini.exe`. macOS: open `Codex Mini.app`.
Install Codex CLI separately. On launch, Mini connects automatically and uses an existing login. If you are signed out, choose **Sign in** to open your default browser. Finish authentication there; Mini updates the connection automatically. You can reopen or copy the sign-in link, cancel, or retry. If the CLI is missing, the connection screen links to its official installation guide and the CLI path setting.

Windows builds are unsigned. macOS bundles are ad-hoc signed, not notarized.

## Run from source

Use the Rust toolchain pinned in `rust-toolchain.toml` and Python 3.11+. Linux supports X11 or Wayland. The default build uses tiny-skia software rendering. [Codex CLI](https://github.com/openai/codex).
Protocol diagnostics checked with CLI 0.160.1 and 0.169.0-alpha.11.1.

```sh
codex login
./scripts/build.sh
./run.sh --cwd /path/to/project
```

Pick a project to connect automatically. You can optionally add instructions in Project Edit. `연결` (Connect) also starts or retries a connection. Select a model from the chat header, then type.
`Enter` sends. `Shift+Enter` adds a line. `Esc` closes settings.
`Ctrl`/`Cmd` + `+` (or `=`), `-`, and `0` enlarge, shrink, and reset the entire interface.
Settings and the chat header's `···` menu also offer zoom controls (75–200%). Zoom is saved across restarts and combines with the display's DPI scaling.

The normal window starts centered at 900 × 600, limited to 80% of the monitor.
The minimum is 560 × 440, reduced further when needed to fit a small screen.
These OS logical dimensions stay the same when UI zoom changes. Drag the native
title bar to move the window and its edges to resize it. Projects and
recent chats stay on the left when there is room. Drag the divider to resize the
navigation area (200–340 logical pixels). Its width and visibility are remembered.
Below 900 logical pixels, navigation opens as an overlay. Escape or clicking its
backdrop closes it. Narrowing or zooming does not overwrite the desktop preference.
The toolbar names the current project and chat. The status bar shows the working
folder, connection and running tasks; it is omitted in short zoomed windows.
The composer stays at the bottom even in a new chat.

| Shortcut (`Cmd` on macOS) | Action |
| --- | --- |
| `Ctrl+N` | New chat |
| `Ctrl+B` | Toggle navigation |
| `Ctrl+L` | Return to chat and focus the composer |
| `Ctrl+,` | Settings |

Open Settings to choose English or 한국어 and Light or Dark. Changes apply immediately and persist across restarts. The default is Korean / Dark. Chats, project names and Codex replies keep their original text.

Under **Settings → General → GPU acceleration**, choose whether to use GPU
rendering. The app starts with software rendering by default. Use **Quit**, then
open Mini again to apply a change. Settings shows the active renderer. If GPU
initialization fails, Mini uses software rendering.

Pretendard Regular and Bold are embedded for consistent Korean and English text on all three platforms. No separate Korean font installation is required for the UI. A custom font works too: `CODEX_MINI_FONT=/path/to/font.ttf ./run.sh`.

## Chat controls

- Messages sent during a running task are added to that same task immediately. During context compaction or initial chat preparation, wait for the chat to be ready.
- Your messages appear on the right immediately and reconcile with server history. Failed follow-ups are restored to the composer, or kept in a copyable failure entry if you have already started a new draft.
- Switching projects connects the selected project automatically. Inactive idle connections close, including completed background chats in the same project; running tasks and pending approvals keep their connections until finished. Returning to a suspended chat reconnects and restores its history, model, effort and draft. Auto-accept resets when a connection closes.
- You can add projects during work. They are saved without switching away from the active task; select them whenever needed. Changing a project's folder waits for that project's work to finish. Idle chats reconnect in the new folder and keep their drafts.
- Model selection lives in new chats, outside Settings. The account's model catalog supplies the choices.
- The composer has a visible **Auto-accept off/on** button. Open its sliders button to change effort or use the same auto-accept toggle. Effort applies to the next message; an in-flight response keeps its original effort. Model and effort are remembered per chat.
- The effort control's tooltip includes a local suggestion based on project instructions and the available catalog. It does not call a model or guarantee the best choice.
- Open the `···` button next to a recent chat to move it to another project, delete it, or copy its ID. **Compact**, **Usage** and **Resources** are in the chat header's `···` menu.
- Moving preserves history. On resume, future work uses the destination project's folder and instructions; existing files are not moved.
- Delete requires confirmation and permanently removes the Codex thread and its child threads. Working files and the separate usage journal remain. Failed requests keep the chat in the list.
- Automatic compaction runs after a successful turn when the reported latest context usage reaches 80% of the reported model context window. It waits for compaction completion before accepting another message. If the server omits the context-window measurement, Mini cannot trigger the threshold; Codex's own automatic compaction still follows its configuration. Manual compaction remains available.
- Project instructions are optional when creating, editing, sending or resuming a chat.
- Auto-accept handles pending and future command, file change and permission requests for the current connection. It starts off and resets on disconnect. Questions still need your answer. Requests with an empty or incomplete preview stay manual: allow them once or decline them in the app. Auto-accept skips them. Permission requests without permission details cannot be allowed.

## Lightweight display and execution

- Replies render basic Markdown, including lists, links and code blocks. The copy icon copies the complete retained message. The source icon opens read-only selectable text. Hover either icon for its label.
- Command logs and diffs start collapsed. Expand only the output you need; failures show a short tail. Display text remains bounded to 64 KiB per item, 160 items and 2 MiB per conversation. This does not delete Codex session files.
- Initially only 40 retained messages are laid out. **Show more** reveals another batch. **Earlier messages** fetches another 20 turns only when requested. Older pages keep a bounded window; the down-arrow button (**Latest messages**) reloads recent history. This is separate from model context compaction.
- Settings defaults to **one concurrent task**. New turns in other chats wait in FIFO order; follow-ups to the running turn still go through immediately. Canceling a queued turn restores its text. The queue is in memory, not a persistent job service. Context compaction also waits for an execution slot.
- A queued turn keeps its submitted model and effort. Project instructions and per-project options are read when its new conversation starts.
- Status shows whether the chat is connecting, working, compacting or waiting for input, plus elapsed time and the active command. **Stop** interrupts the current turn.
- **Usage** in the chat header shows account quota windows, reset countdowns, current context and the current/latest turn's input, cached input, output and reasoning tokens. Values update when the CLI sends usage/limit events; token counts are not estimated from streamed text. **Refresh** requests account limits without a model call. **View history** includes running background chats and completed records; JSON export includes the observed live records without duplicates. Unsupported/missing limits remain unknown rather than showing a made-up allowance.
- **Resources** separates the GUI, its Codex backends and child tools. CPU/RSS are sampled by a worker only while this panel is visible, every two seconds. The first CPU sample is a baseline; per-process CPU can exceed 100% when multiple cores are used. The panel also shows recent transport/desktop diagnostics.
- Protocol wake-ups are bounded and coalesced to roughly 30 updates/second. Input events remain immediate. The async executor uses one worker. An idle chat has no application polling timer. Elapsed-time clocks run for visible active chats or usage views; quota reset countdowns update while the usage view is visible. There is no recurring quota network poll. A visible focused editor can still redraw its caret; hidden windows skip Markdown parsing and UI layout.
- Composer typing, Korean IME preedit, caret movement and scrolling do not rescan Markdown or request automatic history scrolling. Unchanged message widgets are retained until their content, expansion, theme or zoom changes; the renderer still handles window resizing. Backend event draining yields after four milliseconds per conversation so stream bursts leave time for input.
- Korean composing syllables are displayed underlined before commit. A small patch to the bundled winit 0.30.13 keeps the X11 composition session alive across syllable commits, so subsequent Fcitx Hangul preedit updates are delivered immediately.
- Installers and portable releases include both renderers. For a local source build, use `--features gpu` on Linux/macOS or `-Gpu` in PowerShell to include wgpu. Use Settings → General to switch and compare performance on your machine.

## Background work and notifications

Closing the window keeps Codex and the current chat running. Use the tray menu's **Open** to return to the same conversation, including streamed replies and your draft. **Hide** in the header's `···` menu does the same without closing the window manually.
On Linux, launching Mini a second time activates the existing window, including a hidden or minimized one. Ownership is atomic on the desktop session's D-Bus and is released when the app exits. Diagnostics and isolated UI previews do not activate the normal app. Other platforms retain their previous launch behavior.

- Windows: the notification-area tray icon; left-click to reopen, right-click for the menu. Task notifications use the native tray notification API.
- macOS: the menu-bar status icon and its Open / Quit menu. Notifications use the system AppleScript notification service; allow notifications for the script notification sender in macOS settings if needed.
- Linux: a StatusNotifierItem in the desktop panel (for example LXQt or KDE), with native desktop notifications over the session D-Bus. The Linux build does not require GTK. If there is no compatible tray host, closing minimizes the window so it can still be restored from the taskbar.

**Settings → Notifications** controls completion, failure, approval and question notifications. Completion and failure notifications include the project name and state; approval and question notifications ask you to check the app. Completion is reported once per task; automatic context compaction does not send a completion alert. OS notification permissions and Do Not Disturb still apply.

To stop the app, choose **Quit** in the header's `···` menu or **Quit app** in the tray menu. Quitting during work asks for confirmation, then stops that app's Codex process. Hiding the window does not disconnect or restart Codex. Background work lasts for the current login session; this is not a boot-time service.

Native Linux tray and notification integration can be tested without affecting your desktop:

```sh
dbus-run-session -- env CODEX_MINI_PRIVATE_BUS_TEST=1 cargo test --locked native_tray_activation_and_notification -- --ignored --nocapture
```

## Spend less. Maybe.

Open `설정` (Settings) for the current project's reasoning effort, skill, MCP and RTK options. Open `사용량` (Usage) from the sidebar, Settings or chat menu for token records.

- Actual input, cached input, output and reasoning counts. Up to 200 recent records, including running chats. **Copy JSON** exports the displayed records to the clipboard.
- Per-project reasoning effort. Start with `medium`. Raise it for difficult work.
- Exclude unused skills and MCP servers. New chats pick up the changes.
- Optional RTK filter. Plain `cargo test`, `clippy`, `build`, `check` commands only.

Run `./scripts/install-rtk.sh` in a source checkout or portable release. For an installed copy, such as a `.deb` or an app moved to Applications, run `./scripts/install-rtk.sh --installed` from the source checkout or portable release. This installs RTK in Mini's settings folder (`$XDG_CONFIG_HOME/codex-mini` when set, otherwise `~/.config/codex-mini` on Linux or `~/Library/Application Support/codex-mini` on macOS).

The installer pins RTK OSS 1.2.0 and checks its SHA-256. The automatic RTK hook supports Bash on Linux and macOS. Restart Mini, then enable **Cargo output → RTK filter** under the current project's settings. New and resumed chats can run without the filter if RTK is unavailable. The hook runs only when Codex trusts it.

RTK may omit useful detail. Follow its recovery hint where available, or disable the filter and rerun.
Its telemetry is disabled for Mini's rewritten commands.

Cached tokens are part of input. Reasoning tokens are part of output.
Resumed chats may show partial measurements. These are counts, not a savings claim.
The bill remains your problem.

## Local files

Settings and usage: `~/.config/codex-mini/` on Linux, `~/Library/Application Support/codex-mini/` on macOS, `%APPDATA%\codex-mini\` on Windows. `XDG_CONFIG_HOME` overrides this on all platforms.
Usage records contain counts and run metadata, not prompts or replies.
Settings contain project paths/instructions and recent-chat titles derived from the first 100 bytes of submitted prompts. Keep settings, usage and benchmark output private. On Unix the Mini settings directory and newly saved settings file use owner-only permissions.
Codex still stores its own sessions. RTK may store command output for recovery.

Project savings options leave shared Codex configuration alone.
The separate global settings editor changes shared files and keeps backups.

## Checks

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
# Headless software-rendered layout review, including Korean and 150% zoom:
cargo test --locked render_desktop_review -- --ignored --nocapture
# Optional rendered review (requires a graphical session):
./dist/codex-mini --ui-smoke dist/ui-dark.png
./run.sh --diagnose
```

The diagnostic checks the app-server connection. No model request.

## Licenses

Mini: [MIT](../LICENSE).

| Dependency | License |
| --- | --- |
| Iced | MIT |
| tiny-skia | BSD-3-Clause |
| serde / serde_json | MIT OR Apache-2.0 |
| libc | MIT OR Apache-2.0 |
| toml_edit | MIT OR Apache-2.0 |
| sysinfo | MIT |
| RTK OSS (optional) | Apache-2.0 |

Dependency versions, transitive licenses and bundled-font notices:
[THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).
