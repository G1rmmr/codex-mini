# Moru icon

Original vector artwork created for this project: an ivory M monogram and mint
underline on a dark rounded tile. It contains no OpenAI, Codex or Apple logo.
The source artwork is MIT-licensed under the repository LICENSE.

`moru.svg` is the editable source. `moru-source.png` is the 1024 px export,
`moru.png` is the 256 px launcher image and `moru-64.rgba` is the embedded
64 × 64 RGBA8 window/tray image. Raster exports use ffmpeg's librsvg renderer
and Lanczos scaling. The app reads the embedded pixels once at startup.

Regenerate exports with the three ffmpeg commands documented in
`scripts/export-icon.sh`. The artwork has transparency outside the tile.
