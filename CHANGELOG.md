# Changelog

## 1.1.3 — 2026-12-03

- Keep queued project tasks and drafts available through project switches,
  reconnections and failed sends. Let eligible work proceed past a blocked task.
  Reconnect idle chats in the updated folder when a project's directory changes.
- Keep the chat composer focused when returning to it, changing layouts or
  receiving replies and approvals. Reject oversized edits without sending a stale draft.
- Let projects and saved chats open when optional RTK or its configuration is
  unavailable. Support a per-user RTK installation for packaged builds.
- Preserve unreadable settings files and keep receiving backend diagnostics
  after an oversized or invalid log line.

## 1.1.2 — 2026-12-02

- Add GPU acceleration to Settings → General and show the active renderer.
  The preference applies at the next startup. The app starts with software
  rendering by default and falls back to it if GPU initialization fails.
- Include the GPU renderer in Windows Setup, macOS DMG, Debian and portable builds.

## 1.1.1 — 2026-12-01

- Use the centered white-on-black icon across Windows, macOS and Linux.

## 1.1.0 — 2026-11-30

- Add Windows Setup, macOS DMG and Debian installers alongside portable archives.
- Reopen the existing workspace when launching Mini again from the tray or menu bar.
- Find the Windows Store Codex CLI after updates. Choose project folders with
  a native dialog and remove projects from the sidebar without deleting files.
- Move model selection next to Send, simplify global settings, and clip text
  correctly when editing long documents with the software renderer.

## 1.0.0 — 2026-11-29

- Fix unintended spaces and scrambled Hangul on X11/Fcitx by coalescing IME
  cursor updates until forwarded input has settled. Preserve Hangul composition
  across syllable commits without changing intentionally typed spaces.
- Keep the Codex Mini name and selected code-knot icon, with clear independent,
  unofficial-client and non-affiliation notices.
- Improve the desktop workspace, narrow-window navigation, zoom, Korean input
  feedback and incremental text repainting. Linux supports activating the
  existing window on a second launch.
- Restrict Linux instance-activation code to Linux, fixing strict Clippy builds
  on Windows and macOS.
- Refresh the complete dependency inventory, preserve upstream author and
  license notices, document local patches and include Pretendard's OFL license.
- Bind release archives to source, executable and license hashes. Reject stale
  inputs, embedded personal build paths, private backups and credential formats.
- Verify native XIM input at four speeds, software-rendered Korean UI in both
  themes, minimum windows, HiDPI/150% zoom, and protocol and privacy regressions.

The app uses a separately installed Codex CLI and the user's own account.
Windows builds are unsigned. macOS Apple Silicon bundles are ad-hoc signed,
not Developer ID signed or notarized.
