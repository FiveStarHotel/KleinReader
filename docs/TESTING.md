# Verification

The repository contains only generated fixtures, including tests/fixtures/sample.pdf (from upstream Folio's fixture generator) and docs/showcase.pdf (synthetic vector chart created for the screenshots).

The V9 source passed 130 headless tests, 0 failures, and one upstream network-only test intentionally ignored. Tests cover zoom/preview replacement, tab behaviour, selection, search, settings persistence and contrast, layout invariance plus original upstream coverage. Actual offscreen DX12/WGPU tests independently exercised the optical popup and all four themes. The screenshots were generated from the same V9 source using a synthetic showcase PDF; they are not live desktop captures.

What a frame of glass costs the GPU: `cargo test --release --locked -p rf-glass cost_of -- --ignored --nocapture`.

To recreate the accent screenshots on Windows with a compatible GPU, download PDFium first and run:

~~~powershell
New-Item -ItemType Directory -Force .\target\accent-demo | Out-Null
$env:ICED_TEST_BACKEND = "wgpu"
$env:WGPU_BACKEND = "dx12"
$env:KLEIN_READER_TEST_GRAPH = (Resolve-Path .\docs\showcase.pdf).Path
$env:KLEIN_READER_ACCENT_QA = (Resolve-Path .\target\accent-demo).Path
cargo test --release --locked --target x86_64-pc-windows-gnu klein_reader_accent_gpu_visual -- --nocapture --test-threads=1
~~~

Open the generated PNG files in target/accent-demo. Do not reuse a populated snapshot folder for a new visual baseline.

The executable also supports a no-window zoom regression helper: KleinReader.exe --zoom-test <synthetic-pdf> <report-path>. This exercises the same PDF engine and preview/tile promotion path used by the viewer. A no-window --accent-probe <report-path> reads (does not change) the Windows accent. Hidden renderer capability testing is available with --glass-probe <report-path>. A capability probe is not a live glass visual test.

## V9 portable release smoke checks

The portable release was rebuilt from the same runtime source, lockfile and vendored sources with machine-specific path remapping. A fresh extraction of the portable ZIP passed the no-window synthetic PDF zoom regression (13 settled and 24 superseded zoom requests), Markdown export from the upstream synthetic fixture, read-only Windows accent probe and hidden DirectComposition/COPY_SRC capability probe. No visible desktop capture was attached. The prior V9 implementation was tested with native Word export; Word COM was not rerun during packaging to avoid interfering with another Word session. The public fetch helper was exercised against the exact official archive and a second invocation verified the cached DLL. The equivalent locked sanitized build completed; the public build helper was syntax-checked, not rerun on a separate clean Windows machine.

## V10 branding verification

The approved transparent PNG is used by Iced for the window icon, and the matching nine-size ICO is linked into the Windows EXE for Explorer/taskbar. The hidden `--glass-probe` also reports the actual HWND icon bitmap dimensions. This probe does not activate a visible window or capture the desktop.
