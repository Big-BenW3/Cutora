# Cutora

**Free timeline video editor — desktop app, headless CLI, and MCP server over one Rust core. No paywall. No credits. Works offline.**

[![Rust 2024](https://img.shields.io/badge/rust-edition%202024-orange)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-magenta)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-165%2B-brightgreen)](#testing)
[![FFmpeg](https://img.shields.io/badge/ffmpeg-8.1.3-blue)](#stack)

Cutora lets you make video by placing clips, pictures, words, stickers, music and effects on lanes, watching the result, and exporting an MP4 — with the classic timeline-editor layout you already know. Every editing control and every export quality present in the app is usable and exportable. There is no subscription module, no credit meter, no locked 4K.

Three surfaces share one brain over the same job folder:

| Surface | Binary | Use it for |
|---|---|---|
| 🖥️ Desktop | `cutcut-desktop` | Click-and-drag editing (GPUI window) |
| ⌨️ CLI | `cutora` | Batch night jobs, scripts, tests (`--json`) |
| 🤖 MCP | `cutcut-mcp` | Let Claude / Codex / Cursor drive the timeline while you watch (and undo with one click) |

> **Docs site:** open [`website/index.html`](website/index.html) in a browser, or start at [`website/docs/`](website/docs/index.html) for the full guides (CLI reference, desktop tour, MCP setup).

---

## Quickstart

```bash
cd Cutora
cargo build --release
# binaries: target/release/cutora  target/release/cutcut-mcp
```

```bash
# 1. New vertical job
mkdir ep01 && cd ep01
cutora new "Episode 01" --shape 9:16 --fps 30

# 2. Import (copied into assets/, folder stays portable)
cutora import ~/Videos/clip.mp4
cutora list            # note the clip id

# 3. Edit: split at 4s, trim the second half
cutora split <id> --at 4s
cutora trim <new-id> --start 1s
cutora undo            # same stack the desktop and AI use

# 4. Preview a frame (real decode when ffmpeg is present)
cutora preview --at 5s --width 540 --out frame.png

# 5. Export with live progress (needs ffmpeg: moon run media:setup)
cutora export --out ep01.mp4 --format mp4 --quality high --wait --stream

# 6. Health check
cutora doctor
```

**AI editing via MCP** (stdio JSON-RPC — point any MCP client at the binary):

```json
{ "mcpServers": { "cutora": { "command": "cutcut-mcp", "args": ["--dir", "./ep01"] } } }
```

Writes are confirm-gated (`4001 confirmation required` + human summary → re-call with token → `undo_id`), checkpointed per batch, and undoable from the desktop with Ctrl+Z.

**Desktop GUI:**

```bash
cargo run -p cutora-desktop --features gui
```

Light = white + magenta `#E6007A` · Dark = black `#0A0A0B` + magenta `#FF2D9A`.

---

## How it works

A job is a folder. Four JSON files describe everything; media lives beside them as local copies:

```
my-job/
  project.json tracks.json materials.json keyframes.json
  assets/video|audio|image/  proxies/ thumbs/ waves/  .lock  .bak/
```

**The one rule that keeps the three surfaces from diverging:** desktop widgets, CLI subcommands and MCP tools never touch `tracks.json` directly. They build an `Action` and call `Editor::dispatch`, which validates → quantises time to frames → mutates → pushes undo → prunes empty lanes → recomputes duration → saves atomically → broadcasts `TimelineChanged`.

```
Desktop (GPUI) ─┐
CLI (clap)     ─┼──▶ Action → CommandManager → editor ops → atomic save → broadcast
MCP (server)   ──┘                                  ▲ undo stack ▲
```

**Non-negotiables (enforced in code, not just docs):**

1. Time is `i64` microseconds, frame-quantised on write (`40f@30 = 1333334±1`, `185f = 6166666` — imported drafts truncate, never round).
2. Saves are atomic: `*.tmp → fsync → rename → .bak`. Kill mid-write → reopen gets the last good version.
3. Schema `version` gates on major; unknown future keys are ignored with a warning, never silently migrated.
4. New effect/property = definition + registry + test; desktop/CLI/MCP inherit it.
5. No network in V1 paths. LGPL only: pinned FFmpeg 8.1.3 shared libs, no GPL filters.

## Workspace layout

```
Cutora/
  Cargo.toml                 # virtual workspace, resolver 3, shared lints
  apps/
    cli/        cutora           — clap CLI, exit codes 0/2/3/4
    desktop/    cutcut-desktop   — GPUI shell (gui feature) + headless-tested state
    mcp/        cutcut-mcp       — stdio JSON-RPC server, confirm-gated writes
  crates/
    cutora-time         MediaTime(i64 µs), parse (6.5s/250ms/12f@30/HH:MM:SS:FF)
    cutora-model        pure serde types (Project/Scene/Track/Segment/Material/Keyframe)
    cutora-persist      new/load/atomic save/lock/validate/legacy draft import (path-sanitised)
    cutora-editor       the ONLY mutator: CommandManager + undo/checkpoint + broadcast
    cutora-actions      named Action catalogue + keybinding migrations
    cutora-media        subprocess FFmpeg 8.1.3 probe/decode/thumbs/waves (stub only for headless tests)
    cutora-gpu          real wgpu texture pool + blit (headless fallback when no GPU)
    cutora-effects      chroma-key, background, grade, blur, bloom CPU kernels + catalogue
    cutora-masks        SDF shapes + feather alpha + model stack compositing
    cutora-compositor   keyframed scene builder + CPU alpha-blend (malformed-frame safe)
    cutora-export       ffmpeg-CLI encode, timeline audio mux, NDJSON progress, cancel-safe
    cutora-params       param definitions, channel layouts, sRGB math, coerce()
    cutora-animation    property registry + resolve-at-time + easing
    cutora-audio        offline timeline mixer (speed/reverse/fades), LUFS, retime/pitch-keep
    cutora-textgfx      SRT import, bitmap titles, karaoke timing
    cutora-mcp          protocol framing, tool catalogue, confirm-gated session
  website/              landing page + docs site (open index.html)
  docs/branding.md      signature tokens: white/black + magenta
```

Dependency arrows point down only: `model` has zero I/O/GPU/FFmpeg types, so its tests run in milliseconds.

## Stack

| Job | Choice |
|---|---|
| Language | Rust 2024, workspace resolver 3 |
| Desktop UI | GPUI 0.2.2 (`gui` feature; headless logic fully tested without it) |
| CLI | `clap` 4 derive |
| MCP | JSON-RPC 2.0 over stdio, LSP-style framing |
| Draw | `wgpu` 0.20 + WGSL (`Rgba8UnormSrgb`), CPU compositor default |
| Media | Pinned FFmpeg **8.1.3 LGPL shared** (subprocess CLI, never linked, never GPL) |
| Audio out | Desktop preview (visual) / offline timeline mix + ffmpeg mux (export) |
| Tests | `cargo test` (270+ headless tests; disk tests need a real machine, not a sandbox) |

## Testing

```bash
cargo test --workspace        # everything green on a real machine
cargo test -p cutora-time -p cutora-model -p cutora-params \
  -p cutora-animation -p cutora-audio -p cutora-textgfx \
  -p cutora-media -p cutora-compositor -p cutora-export -p cutora-editor
```

Headless-first: pure-logic suites (time parsing, round-trips, coerce, resolve, mixer, SRT, compositor pixels, export progress, editor dispatch matrix, MCP confirm flow) run anywhere. The only disk-touching tests (atomic-save round-trips) require real file writes — sandboxed CI blocks those by design; they pass on any dev machine.

## Security model

- Timeline draft (`draft_content.json`) import **never** reads, copies or executes draft `path` fields — absolute `C:\…` paths are dropped with a warning; the timeline still opens.
- CLI `import` keeps only the final filename; `../../etc/x.mp4` lands inside `assets/<kind>/` and cannot escape the job.
- Compositor returns typed errors on malformed/short/zero-size frames instead of panicking in the render path.
- Export cancellation deletes the partial file; saves are atomic with `.bak` rotation.
- MCP writes are confirm-gated with anti-bait-and-switch tokens (approval binds to exact args), checkpointed per batch, and share the desktop undo stack.

## Roadmap

- **V1 (here):** desktop + CLI + MCP over one core. Done when all three do import → trim → caption → export on the same folder, kill-test passes, offline test passes, 4K offered free.
- **Phase 3b+:** MCP Streamable-HTTP transport (stdio is the V1 transport).
- **V2 (later):** same core, SwiftUI (Metal) + Kotlin/JNI (Vulkan) shells, touch timeline — no core rewrite.

## License

MIT. FFmpeg ships as shared LGPL libraries with `COPYING` + build flags (see `moon run media:setup`); no GPL code is linked.
