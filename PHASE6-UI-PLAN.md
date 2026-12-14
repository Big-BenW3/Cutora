# Phase 6 — Full Desktop UI Plan (CapCut-parity)

## 0. Tech stack confirmation

**What builds the desktop app:**
- **Language:** Rust (edition 2024)
- **GUI framework:** GPUI 0.2.2 (`gpui = { version = "0.2.2", optional = true }` behind `--features gui`)
- **Binary:** `cutcut-desktop` (package `cutora-desktop`), crate `cutora_desktop`
- **Entry point:** `apps/desktop/src/main.rs` → `shell_gui::run_in(&dir)` → `Application::new().run` → `cx.new(Shell)`
- **Single mutation throat:** `cutora_editor::Editor::dispatch` (shared with CLI/MCP)
- **State entity:** `Shell` owns `Editor` session + `ShellState` (selection, playhead, zoom, theme)
- **Theme:** `cutora_desktop::theme::Theme` — light `#FFFFFF` + `#E6007A`, dark `#0A0A0B` + `#FF2D9A`
- **WSL/Wayland guard:** `wsl_wayland_strip()` already in `shell_gui.rs`
- **Visual spec:** `design/Cutora – Desktop UI.html` (authoritative HTML/CSS reference), `design/Cutora Neon Video Editor Showcase.png`, `design/Cutora Video Editor Brand Board.png`, logo assets + theme styles in `design/`
- **GPU:** Not required for CLI/MCP. Desktop preview surface uses wgpu backend via `cutora-gpu`; CPU compositor is the default render path (verified: window opens on Intel HD Graphics 4000).

**Rule: no partials, no stubs.** Every screen and panel below must be functional, not text placeholders.

---

## 1. Design principles
- **Implement the design, don't reinvent it.** The `design/` folder is the visual spec: splash, 2 onboarding screens, editor workspace, logo assets, theme tokens. Port them into GPUI — HTML is only a bridge to code. Timelines in GPUI should match the design's layout, colors, and component structure, not a fresh guess.
- **Editing surface must not overwhelm.** Progressive disclosure (see §6): first launch shows only splash → onboarding → tutorial gate → home. Workspace unlocks after a project exists. Inspector shows only relevant tabs per selection; advanced controls hide by default.
- **Single throat**: All panel mutations route through `Editor::dispatch`. Desktop subscribes to `EditorEvent::TimelineChanged` and reads `shell.bundle()` fresh every frame.
- **Tutorial on first launch**: 2-screen onboarding + 3-step guided tutorial, skippable, re-accessible from Help.
- **Brand first**: Light `#FFFFFF` + `#E6007A`, dark `#0A0A0B` + `#FF2D9A`. Zero `capcut|vipbiz|purple` references. Zero `Co-authored-by` trailers.

---

## 2. Screen flow

### A. Splash / cold launch (first launch only)
- Centered Cutora logo from `design/` logo assets (magenta `#FF2D9A` on dark `#0A0A0B`, white on light).
- "Cutora — Free Timeline Video Editor".
- Progress: "Loading editor…" → "Checking tutorial…".

### B. Onboarding screen 1 of 2 — Welcome & what Cutora does
- Headline: "Powerful Editing Made Simple".
- Subhead: "Trim, cut, and enhance your videos with a smooth, modern timeline."
- Feature cards: Fast & Lightweight, Feature Rich, Open Source.
- Skip button + Next button (pill 1/2).

### C. Onboarding screen 2 of 2 — Setup & preferences
- Headline: "For Developers, By Developers".
- Subhead: "Integrate with our powerful CLI, MCP and headless mode."
- Feature cards: CLI & Headless, MCP Integration, Open Source Ecosystem.
- Theme toggle: Light / Dark / System (default dark) — use theme styles from `design/`.
- Default job folder picker.
- Auto-save toggle (on by default).
- Back button + "Get Started" button (pill 2/2).

### D. Tutorial gate (first launch only)
- "Before you start, a 2-minute tutorial?"
- Start tutorial → Tutorial screen 1.
- Skip → Home screen.
- Tutorial skippable but re-accessible from Help menu.

### E. Tutorial screens (guided, 3 steps)
- **Step 1 — Import & Place:** Drag a video into the media bay, drop it onto track V1. Highlight import button and track lane. Next → Step 2.
- **Step 2 — Edit:** Trim a clip head/tail, add a dissolve transition between two clips, add a text overlay with the "pop" template. Inspector panel updates live. Next → Step 3.
- **Step 3 — Export:** Click magenta Export button, choose 1080p/high, progress bar, "Export complete" toast.
- "Finish tutorial" → Home screen with empty project ready.

### F. Home screen (returning users / after tutorial)
- "Really nice" home: recent projects list (name, thumbnail, last edited, duration).
- Center: Big magenta "New Project" button, "Open Folder" button.
- Quick tips carousel.
- Bottom: Version, docs link, Report issue.

### G. Main editor workspace
Match `design/Cutora – Desktop UI.html`:
- Top bar: project name dropdown, Menu, Save, magenta Export, window controls.
- Left nav: Media, Audio, Text, Effects, Transitions, Elements, Filters, Adjustments.
- Center: Preview canvas (16:9), transport (prev/play/next, aspect ratio, fullscreen).
- Right: Inspector with contextual tabs (Video / Audio / Speed / Animation → Transform, Blend, etc.).
- Bottom: Timeline ruler, V1/V2/A1 lanes, clips, playhead, zoom/snap toggles, undo/redo/split/delete.

---

## 3. Panel specifications (all functional, no text stubs)

### Media browser (left sidebar)
- Tabs: Media, Effects, Masks, Text, Audio, Captions (design's Local / Stock / AI Tools tabs also acceptable).
- Media grid: thumbnails for imported video/audio/image.
- Drag from media bay → timeline track.
- Drop zone: "Drop files here or click to upload".
- Right-click: rename, delete, reveal in folder, extract audio.

### Preview panel (center)
- Video canvas at project canvas resolution, fit to window.
- Play/pause, stop, skip forward/back, frame-step.
- Playhead scrubbing synced to timeline.
- Aspect ratio selector (16:9, 9:16, 1:1, 4:3).
- Fullscreen toggle.

### Timeline panel (bottom)
- Magnetic tracks: V1 (main video), V2 (overlay), A1 (audio), TextAuto (captions).
- Clips render with waveform/thumbnails where available.
- Trim head/tail by dragging edges.
- Split at playhead (scissors tool).
- Move clips, cross-track moves with overlap rejection (visual red highlight).
- Ripple delete toggle.
- Transitions: drag from Effects → between clips (dissolve/wipe/fade).
- Keyframe diamonds on clip bars for transform.x, volume, etc.
- Playhead vertical line synced to preview.
- Resizable timeline height (gutter drag).

### Inspector panel (right)
Context-sensitive by selection:
- **Clip selected**: Transform (scale, position X/Y, rotation), Blend (opacity, mode), Speed, Volume, Fades, Visible.
- **Text selected**: Content, font, size, color, background, align, template (static/pop/fade/slide-up/slide-left/bounce/typewriter).
- **Effect selected**: Params for that effect (grade: exposure/contrast/saturation/warmth/temperature/tint; sharpen: radius/amount; denoise: strength; vignette: strength/softness; mosaic: block_size; HSL curves: sat/lum polylines; LUT: `.cube` file picker).
- **Mask selected**: Shape (circle/rect/linear/mirror/heart/star), center, size, rotation, feather, expansion, invert, keyframe toggle.
- **Transition selected**: Kind (dissolve/wipe/fade-black/fade-white), duration.
- **Multicam selected**: Angle selector + switch timeline + offset us.

### Transport controls (top bar)
- Project name dropdown.
- Play / Pause / Stop.
- Loop toggle.
- Export button: magenta `#FF2D9A` (primary action).
- Undo / Redo (same stack as CLI/MCP).

---

## 4. Feature-to-UI mapping (no partials — every Phase 5 feature)

| Feature | UI location | Control |
|---|---|---|
| Trim / Split / Move | Timeline | Edge drag / scissors tool / drag clip |
| Effects (grade, blur, bloom, chroma-key, background) | Inspector > Effects | Sliders + color pickers |
| Sharpen / Denoise / Vignette / Mosaic | Inspector > Effects | Sliders |
| HSL Curves | Inspector > Effects > HSL | Curve graph editor (sat/lum polylines) |
| 3D LUT | Inspector > Effects > LUT | `.cube` file picker + preview |
| Masks (6 shapes + feather + keyframes) | Inspector > Masks | Shape picker + on-canvas mask overlay |
| Transitions (dissolve/wipe/fade) | Timeline > between clips | Drag from effects, duration input |
| Multi-cam (angles + switches + offset) | Inspector > Multicam | Angle selector + switch timeline + offset us |
| Optical Flow | Inspector > Speed | Toggle + speed slider 0.25–4 |
| Animated Text (6 templates) | Inspector > Text > Template | Dropdown + live preview in canvas |
| Auto Captions (SRT / whisper) | Left sidebar > Captions | Import SRT / Generate from audio |
| Audio Enhance (denoise) | Inspector > Audio | Strength slider |
| TTS / Voice Change / Vocal Isolate | Left sidebar > Audio | Text input / pitch slider / mode toggle |
| Export (4K/8K, upscale, sizes) | Top bar > Export | Format/quality/fps/size/upscale dialog + NDJSON progress |

---

## 5. Progressive-disclosure rules (don't overwhelm the user)

1. **First launch**: Show only splash → onboarding → tutorial gate → home screen with "New Project" / "Open Folder". No timeline, no inspector clutter.
2. **Empty project**: Home screen only. Workspace unlocks after a project is created or opened.
3. **No clip selected**: Inspector shows empty state or basic project settings only. No effect sliders, no mask controls.
4. **Clip selected**: Show only relevant inspector tabs:
   - Video clip → Transform, Blend, Speed, Animation.
   - Audio clip → Volume, Fades, Denoise (no Transform position).
   - Text clip → Content, template, typography (no Blend opacity).
5. **Advanced features gated**: Optical flow, 3D LUT, multicam switches, vocal isolate, HSL curves appear only when the relevant clip type is selected AND the user has toggled "Show advanced controls" (default off) or completed the tutorial.
6. **Tooltips on every icon button** (design already uses `data-t` on timeline buttons — extend to all icons).
7. **Collapsible inspector sections** (design already uses `.sec.cl` collapse — keep this).

---

## 6. GPUI implementation notes

- **Entities**: `Shell` owns `Editor` + `ShellState`, created once per window. Panels (`MediaBrowser`, `PreviewCanvas`, `Timeline`, `Inspector`) are entities created once; state survives frames.
- **Reactivity**: `shell.drain_events()` each frame; `shell.bundle()` read fresh every render.
- **Rendering**: Follow the layout grid from the design: `grid-template-columns: 68px minmax(240px,320px) 1fr minmax(220px,290px)`, `grid-template-rows: 1fr 6px var(--tlh,250px)`.
- **Theme tokens**: Map design CSS variables (`--brand`, `--bg`, `--surface`, `--elev`, `--panel`, `--tx`, `--tx2`, `--tx3`, `--bd`, `--bd-hot`, `--hover`, `--sel`, `--track`, `--wave`, `--stage`, `--r-s`, `--r-m`, `--r-l`) to GPUI styling. Use theme styles from `design/`.
- **Icons**: Use the design's SVG symbol set (`#i-mark`, `#i-bolt`, `#i-grid`, `#i-code`, `#i-scis`, `#i-wave`, `#i-term`, `#i-spark`, `#i-trans`, `#i-shape`, `#i-filt`, `#i-adj`, `#i-up`, `#i-save`, `#i-dl`, `#i-down`, `#i-play`, `#i-pause`, `#i-prev`, `#i-next`, `#i-full`, `#i-undo`, `#i-redo`, `#i-trash`, `#i-eye`, `#i-lock`, `#i-zin`, `#i-sun`, `#i-moon`).
- **Logo assets**: Use the logo assets from `design/` (Cutora mark) on splash, onboarding, title bar, and home screen.
- **GPUI 0.2.2**: `Application::new().run`, `cx.open_window`, `cx.new(Entity)`, `Render` trait per entity.
- **WSL/Wayland**: Keep the existing `wsl_wayland_strip()` guard.

---

## 7. Exit criteria (Phase 6 done)

- Window opens on Windows/Linux/macOS with brand colors (verified on Intel HD Graphics 4000).
- Splash + logo assets from `design/` render on cold launch.
- Onboarding (2 screens) shows on first launch, matching design.
- Tutorial gate + 3-step tutorial completable, skippable, re-accessible from Help.
- Home screen (recent projects + New Project) after tutorial / for returning users.
- Media browser: import, drag to timeline, delete.
- Timeline: add clips, trim, split, move, ripple, transitions, keyframes.
- Preview: play/pause/scrub with real frames.
- Inspector: transform, speed, volume, fades, effects, masks, text, color — all mutating the bundle via `Editor::dispatch`, context-sensitive per selection.
- Export: magenta button opens dialog, 4K/8K/sizes/upscale options, NDJSON progress.
- Undo/Redo works in GUI (same stack as CLI/MCP).
- Progressive disclosure: advanced features hidden until relevant clip selected + advanced mode toggled.
- `cargo test --workspace` green (except known sandbox atomic-persist `PermissionDenied` tests, which pass on real machine).
- `cargo clippy --workspace --all-features` zero errors.
- No `capcut|vipbiz|purple` strings, no `Co-authored-by` trailers.
- UI matches `design/Cutora – Desktop UI.html` visual spec.
