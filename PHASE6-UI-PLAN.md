# Phase 6 — Full Desktop UI Plan (CapCut-parity)

## 1. Design Principles
- **No partials**: Every Phase 5 feature gets a UI surface. No stubbed panels.
- **Brand first**: Light `#FFFFFF` + `#E6007A`, dark `#0A0A0B` + `#FF2D9A`. Zero `capcut|vipbiz|purple` references.
- **Single throat**: Every panel mutation routes through `Editor::dispatch`. Desktop observes `EditorEvent::TimelineChanged`.
- **Tutorial on first launch**: Mandatory 2-screen onboarding + guided tutorial before the empty workspace unlocks.

## 2. Screen Flow

### A. Splash / Cold Launch (first launch only)
- Centered Cutora logo (magenta `#FF2D9A` on dark `#0A0A0B` or white on light).
- "Cutora — Free Timeline Video Editor".
- Progress: "Loading editor…" → "Checking tutorial…".

### B. Onboarding Screen 1 of 2 — Welcome & What Cutora Does
- Headline: "Edit video like CapCut. Free. Local. No subscription."
- 4 feature cards with icons:
  1. Timeline editing (trim, split, move, transitions)
  2. Effects & color (grade, LUT, HSL, blur, chroma-key)
  3. Multi-cam & audio (angle switching, denoise, voice, captions)
  4. Export (4K/8K, upscale, audio mux)
- "Continue" button → Screen 2.

### C. Onboarding Screen 2 of 2 — Setup & Preferences
- Theme toggle: Light / Dark / System (default dark).
- Default job folder picker (where projects save).
- "Auto-save" toggle (on by default).
- "Finish setup" button → Tutorial gate.

### D. Tutorial Gate (if first launch)
- "Before you start, a 2-minute tutorial?"
  - Start tutorial → Tutorial screen 1.
  - Skip → Home screen.
- Tutorial is skippable but re-accessible from Help menu.

### E. Tutorial Screens (guided, 3 steps)
- **Step 1 — Import & Place:** Drag a video into the media bay, drop it onto track V1. Highlight the import button and track lane.
- **Step 2 — Edit:** Trim a clip head/tail, add a dissolve transition between two clips, add a text overlay with the "pop" template. Show the inspector panel updating live.
- **Step 3 — Export:** Click magenta export button, choose 1080p/high, wait for progress bar, "Export complete" toast.
- "Finish tutorial" → Home screen with empty project ready.

### F. Home Screen (returning users / after tutorial)
- Left: Recent projects list (name, thumbnail, last edited, duration).
- Center: Big "New Project" button (magenta), "Open Folder" button.
- Right: Quick tips carousel.
- Bottom: Version, docs link, Report issue.

### G. Main Editor (the workspace)
Top bar: project name, transport (play/pause/stop), magenta Export button, undo/redo.
Left: Media Browser (Media, Effects, Masks, Text, Audio, Captions tabs).
Center: Preview canvas at project resolution + timeline scrubber.
Right: Inspector (context-sensitive properties).
Bottom: Timeline with magnetic tracks V1, V2, A1, TextAuto + zoom and snap toggles.

## 3. Panel Specifications (all functional, no text stubs)

### Media Browser (left sidebar)
- Tabs: Media, Effects, Masks, Text, Audio, Captions.
- Media grid: thumbnails for video/audio/image imported into the job.
- Drag from media bay → timeline track.
- Right-click: rename, delete, reveal in folder, extract audio.

### Preview Panel (center)
- Video canvas at project canvas resolution (fit to window).
- Play/pause, stop, skip forward/back, frame-step.
- Playhead scrubbing with real-time frame decode (FFmpeg when present, placeholder otherwise).
- Safe zones, rulers, zoom-to-fit toggle.

### Timeline Panel (bottom)
- Magnetic tracks: V1 (main video), V2 (overlay), A1 (audio), TextAuto (captions).
- Clips render with waveform/thumbnails where available.
- Trim head/tail by dragging edges.
- Split at playhead (scissors tool).
- Move clips, cross-track moves with overlap rejection (visual red highlight).
- Ripple delete toggle.
- Transitions: drag from Effects → between clips (dissolve/wipe/fade).
- Keyframe diamonds on clip bars for transform.x, volume, etc.
- Playhead vertical line synced to preview.

### Inspector Panel (right)
Context-sensitive based on selection:
- **Clip selected**: Transform (x, y, scale, rotation, alpha, flip), Speed (0.25–4 + optical flow toggle), Volume, Fades (in/out us), Visible.
- **Text selected**: Text content, font, size, color, background, align, template (static/pop/fade/slide-up/slide-left/bounce/typewriter).
- **Effect selected**: Params for that effect (grade: exposure/contrast/saturation/warmth/temperature/tint; sharpen: radius/amount; denoise: strength; vignette: strength/softness; mosaic: block_size; HSL curves: sat/lum polylines; LUT: file picker).
- **Mask selected**: Shape (circle/rect/linear/mirror/heart/star), center, size, rotation, feather, expansion, invert, keyframe toggle.
- **Transition selected**: Kind (dissolve/wipe/fade-black/fade-white), duration.
- **Multicam**: Angle selector + switch timeline + offset us.

### Transport Controls (top bar)
- Project name dropdown.
- Play / Pause / Stop.
- Loop toggle.
- Export button: magenta `#FF2D9A` (primary action).
- Undo / Redo (share stack with CLI/MCP).

## 4. Feature-to-UI Mapping (no partials — every Phase 5 feature)

| Feature | UI Location | Control |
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
| Export (4K/8K, upscale, sizes) | Top bar > Export | Format/quality/fps/size/upscale dialog + progress |

## 5. GPUI Implementation Notes
- **Entities**: `Shell` owns `Editor` session + `ShellState` (selection, playhead, zoom, theme). Created once per window.
- **Panels as entities**: `MediaBrowser`, `PreviewCanvas`, `Timeline`, `Inspector` — each an entity created once, state survives frames.
- **Reactivity**: `shell.drain_events()` each frame; `shell.bundle()` read fresh every render.
- **Theme**: existing `cutora_desktop::theme::Theme` with light/dark brand tokens.
- **GPUI 0.2.2**: `Application::new().run`, `cx.open_window`, `cx.new(Entity)`, `Render` trait per entity.
- **WSL/Wayland**: Keep the `wsl_wayland_strip()` guard already in `shell_gui.rs`.

## 6. Exit Criteria (Phase 6 Done)
- Window opens on Windows/Linux/macOS with brand colors.
- Home screen with recent projects + new project.
- Onboarding (2 screens) shows on first launch.
- Tutorial (3 steps) completable, skippable, re-accessible.
- Media browser: import, drag to timeline, delete.
- Timeline: add clips, trim, split, move, ripple, transitions, keyframes.
- Preview: play/pause/scrub with real frames.
- Inspector: transform, speed, volume, fades, effects, masks, text, color — all mutating the bundle via dispatch.
- Export: magenta button opens dialog, 4K/8K/sizes/upscale options, NDJSON progress.
- Undo/Redo works in GUI (same stack as CLI/MCP).
- `cargo test --workspace` green (except known sandbox atomic tests).
- `cargo clippy --workspace --all-features` zero errors.
- No `capcut|vipbiz|purple` strings, no `Co-authored-by`.
