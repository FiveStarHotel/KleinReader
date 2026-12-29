# Changelog

## Unreleased

HyperGlass costs the GPU far less, with the same picture (at most 2 of 255 apart on the screen). Measured with a 1770 x 1260 window at 150 % over a moving desktop on an Intel UHD: the reader 39 % → 14 % of the GPU, the Windows compositor 24 % → 12 %; over a still desktop both at 0.

- The glass is drawn in parts: the full optics only along the rim and under popups, a cheap pass in the middle, nothing under a page that stands still.
- The captured screen is read in place instead of being copied, and the blur starts at the level the frost needs.
- The glass surface is opaque, so Windows no longer composes the desktop under it.
- The window is redrawn only when something changes, not twice a second.
- On computers with two graphics cards the one that drives the display draws the window. `WGPU_POWER_PREF=high` picks the faster card instead.

## V9 — first public Windows preview

- Portable PDF/Word viewer with tabbed navigation and coherent page zoom.
- Live GPU HyperGlass (adapted from MIT RustyFiles), custom title bar, optical popup blur and edge refraction.
- Floating Settings/Find overlays, stable document position.
- Four base themes, eight independent accent presets, Windows accent and custom HEX.
- Portable local settings, PDFium pinned 151.0.7881.0, upstream update checks disabled.

Initial public package is unsigned. Windows x64; DOC/DOCX need Microsoft Word. See README for limitations and privacy details, and LICENSES.md for all third-party credits.
