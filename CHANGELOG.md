# Changelog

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
