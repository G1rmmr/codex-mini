# Local dependency patches

`winit/` is based on the crates.io winit 0.30.13 source (Apache-2.0), with the
X11 IME changes described here and under **X11 forwarded key ordering** below.
In `src/platform_impl/linux/x11/event_processor.rs`:

- Do not clear `is_composing` on an XIM commit. Fcitx Hangul can commit a
  completed syllable while retaining the same preedit session. Clearing the
  flag drops all subsequent preedit updates until XIM sends another Start.
- Session End and Disabled callbacks still clear the flag as before.

The dependency's version and feature set stay the same. Remove this override
when an upstream version provides equivalent behavior.
The original license is retained in `winit/LICENSE`.

Desktop regression check: type `gksrmf` through Fcitx Hangul (한글) without Space
or Enter. Both 한 and the composing 글 must be visible; continue typing and
backspacing across syllable boundaries, then commit. Latin input and reopening
the window must still work.

## tiny-skia incremental scrolling

`iced_tiny_skia/` is the crates.io 0.14.1 source (MIT), from Iced commit
`0ecf60664df7b8ac7d7aef5f7279d5323027f693`, with two changes in `src/layer.rs`:

- Text damage keeps each item's own transformation when the previous and
  current items use different coordinates or clip bounds. Scrolling culls
  offscreen widgets and can pair an old canvas group with new live text.
  Applying the old group's transformation to the new text erased rectangular
  portions of visible paragraphs instead of repainting their actual location.
- Uncached canvas groups invalidate their full transformed clip, just like
  cached groups. Individual path bounds exclude stroke width and antialiasing,
  and horizontal/vertical paths can have zero area. Updating only those bounds
  left stale or repeatedly blended icon pixels.

The renderer version and feature set stay unchanged. The default build still
uses software rendering and repainting stays event driven. Remove this override
when upstream includes equivalent fixes. The original Iced MIT license is
retained in `iced_tiny_skia/LICENSE`.

`cargo test --locked fast_scroll_incremental_pixels_match_a_full_redraw` compares
partial updates against fresh renders, including Korean Markdown, both themes,
the minimum window, 150% zoom, and single/triple buffer reuse. It permits only
one channel level of rounding at clipped rounded edges. The unpatched renderer
loses thousands of text pixels on this test. Set `CODEX_MINI_SCROLL_REVIEW_DIR`
to an existing directory to also save four representative PNGs for review.

## Runtime renderer selection

`iced_renderer/` is the crates.io 0.14.0 source (MIT). Codex Mini supplies its
startup preference to the fallback compositor and reads the selected backend
and adapter for Settings. An explicit `ICED_BACKEND` still takes precedence
over the app preference. The original license is in `iced_renderer/LICENSE`.

## X11 forwarded key ordering

Codex Mini also changes `winit/src/platform_impl/linux/x11/mod.rs`,
`event_processor.rs`, `ime/mod.rs` and adds `ime/spot.rs`. Cursor position requests
are coalesced per window and sent only after the X event queue is empty and the
input method has been quiet for 100 ms. This prevents synchronous XSetICValues
calls from reordering/re-filtering forwarded keys, which could move spaces and
scramble Hangul. The queue schedules one event-loop wakeup, with no idle timer.

Diagnosis: https://github.com/rust-windowing/winit/issues/4777 .
The delayed-request approach was described by aiongg in
https://github.com/richerfu/winit/commit/23bb19a7a9d196d0073554b8aa8d362e845b77b7 .
All modified Apache files carry an explicit Codex Mini change notice. The upstream
license and author attribution are retained. The implementation stays on 0.30.13.

The documentation-only `winit/docs/res/keyboard_*.svg` files are CC BY-SA 4.0,
not Apache-2.0 or MIT. Their original author, derivative author, source link and
license link are preserved in `winit/docs/res/ATTRIBUTION.md`.
