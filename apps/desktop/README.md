# cutcut-desktop — GPUI window

Native-feeling desktop shell over the shared core. Headless logic (theme, layout, inspector, gestures, preview math) lives in the `cutora_desktop` library and is fully tested without a window; the GPUI rendering is behind `--features gui`.

```bash
cargo run -p cutora-desktop --features gui
```

Layout (classic timeline-editor layout, so muscle memory transfers): top bar (menu, name, undo/redo, **Export ▶**) → left Material panel / middle wgpu preview / right selection-driven inspector → bottom full-width timeline (magnet, ripple, scissors, zoom, keyframe dots).

Branding: light = white `#FFFFFF` + magenta `#E6007A` · dark = black `#0A0A0B` + magenta `#FF2D9A`. No paywall screens exist.

Shortcuts: `Space`/`JKL` transport · `S` or `Ctrl+B` split · `,`/`.` step · `Ctrl+D` duplicate · `Delete` (+ripple) · `Ctrl+Z`/`Ctrl+Y` undo/redo (same stack as CLI + AI).

Full tour, flows and FAQ: [`website/docs/desktop.html`](../../website/docs/desktop.html).
