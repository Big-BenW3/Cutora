# CutCut — 06 Step-by-Step Build Plan with Tests (Full Detail)
> Plain words: what to build first, what proves it works, what to do if it fails. No step starts until the previous check is green.

## 0. Rules that keep it from rotting
1. UI never writes files. Only `editor::dispatch`.
2. Time = `i64` µs, frame-quantised on WRITE (`round_to_frame`). Parsers accept `s/ms/us/frames/timecode`, storage is always µs.
3. Save = write `*.tmp` → `fsync` → `rename` → keep `.bak`. Crash mid-write leaves old good file.
4. Schema `new_version` like `"1.0.0"` bumps only on breaking change. Loader rejects newer major with message, never migrates silently. Migrations are explicit `vN→vN+1` functions + `CURRENT_VERSION` (OpenCut keybindings lesson).
5. New effect/property = definition + WGSL/registry + test. Desktop/CLI/MCP inherit.
6. No network in V1 paths. Unplug test must pass.
7. LGPL: ship `FFmpeg 8.1.3` shared libs + `COPYING.LGPLv2.1 + LICENSE.md + BUILD.md` (exact configure flags). No GPL filters in builds.

## Phase 1 — Core + CLI skeleton (days 1–14, headless proof)
**Files:** `crates/time, model, persist, editor, actions, apps/cli`.

1.1 `time`: `MediaTime(i64)`, `round_to_frame(t,fps)`, fps tables 24/25/30/50/60, truncate (not round) to match CapCut import, `parse_time("6.5s","12f@30","00:00:07:12")`. TESTS: 40f@30 = 1333334±1; 185f = 6166666; parse round-trip.

1.2 `model`: structs `Project{id,name,canvas{width,height,ratio},fps,duration,color_space,config}`, `Scene{id,name,isMain,tracks}`, `Track{id,type,muted,hidden,locked,segments}`, `Segment{id,material_id,target{start,dur},source{start,dur}?,clip{scale,transform,rotation,flip,alpha}?,uniform_scale,speed,volume,visible,extra_refs[],render_index,track_render_index,group_id,common_keyframes}`, `Material` enums per category, `Keyframe{property,material_id,points[{at,values[],curve,graph}]}`. Serde with `deny_unknown_fields=false` + version gate. TESTS: example job JSON round-trips byte-identical; unknown future key ignored with warning.

1.3 `persist`: `new/open/load/save/atomic`, `.lock` (create/delete, stale-lock detection by PID), `validate` (no overlaps, material IDs resolve, durations sum). `capcut_import(draft_content.json)`: map `tracks[].segments[]` 1:1, keep µs, NDC transform, `extra_material_refs` index build, catalogue `resource_id` + derive local path (never absolute `C:\`), text `content` string→structured + flat sync, caption `words` ms→µs segment-relative, out-animation rebase check. TESTS: import 38-file-style fixture → duration matches; missing media → `placeholder_infos` + warning, timeline still opens.

1.4 `editor`: `Command{Trim,Split,Move,Add,Delete,EffectApply,KeyframeSet,...}`, `CommandManager{undo,redo,reactor (prune empty overlay/audio)}`, ops: `trim` (update both ranges + rebase out-anim `start=segDur-animDur`), `split` (divide target+source, duplicate material ref new IDs), `move` (target.start + track), `snap` (magnet candidates: edges, playhead, beats, markers), `ripple` (closegap shift later clips on magnetic lane), `retime` (target≈source/rate round-up), `groups` (multi-select offsets `memberTimeOffsets`). Port classic `timeline/__tests__` (creation, drag, group-move/resize, snapping, placement, update-pipeline). TESTS: split 10s at 4s → 4+6, undo →10; trim head +1s advances `source.start` not `target.start`; overlapping insert rejected.

1.5 `actions` + `cli`: `ACTIONS{desc,category,shortcuts,args}` + keybinding store + migrations, `invokeAction` wrapper (toast/validation). CLI `new/open/list/inspect/import/trim/split/move/delete/duplicate/undo/redo/doctor`. TESTS: `cargo test -p editor -p persist`; CLI script `new→import→trim→open` asserts lengths; `doctor` fails usefully when FFmpeg missing (tells `moon run media:setup`).

**Exit gate:** headless trio passes on Windows+Linux: `cutcut new → import 10s clip → split at 4s → open shows 4+6`.

## Phase 2 — Media + GPU + Export 
2.1 `media` + pinned FFmpeg: run `moon run media:setup` (see 03 §3 for exact download/SHA/extract/configure/make/atomic `.complete` flow). `probe` (use stream ticks, not container rounded), `decode` (packet→frame, HW: NVENC/VideoToolbox/MediaCodec, fallback x264/aac software), `seek` (keyframe+discard, bound readers, idle release — Cap lesson for many segments), `thumbs` (exact tick PNG), `waves` (peaks → `wave_points`), `proxy` 720p for 4K. TESTS: probe fixture matches `ffprobe` ticks; decode frame 150 non-black; seek 10× random → all within 1 frame; missing file → `placeholder` + clear error.

2.2 `gpu` + `compositor`: `GpuContext` (adapter→device, `Bgra8Unorm`, texture pool, `fullscreen.wgsl`), `scene_builder` (active segments at T → resolve → ordered nodes), `effect_preview`, `mask_feather`. TESTS: red-over-blue pixel test; empty passes → returns source (fallback); unsupported surface format → typed `GpuError`, not panic.

2.3 `export`: offscreen target (same compositor) → FFmpeg encode (format/codec enum, `SetRenderSettings`-style keys: resolution, fps, bitrate ladder per quality, `faststart` for MP4), progress channel `{pct,eta}`, cancel flag (drops job, deletes partial). TESTS: 5s timeline → non-empty MP4, `duration ±1 frame`, 2 streams when audio, cancel mid-way leaves no half file. Golden: fixed timeline → fixed PNG hash + MP4 duration.

2.4 CLI: `preview --at --width --out`, `export --wait --stream` NDJSON. Manual: night-batch `.sh` + `tee render.log` runs headless (no DISPLAY, `QT_QPA_PLATFORM=offscreen` where Qt involved).

**Exit gate:** `import clip.mp4 → preview at 5s PNG looks right → export MP4 plays on phone`.

## Phase 3 — Full parity 
3.1 Scenes/bookmarks/selection/clipboard/project manager (create/duplicate/switch, `isMain`, `bookmarks{time,note,color}`).
3.2 `animation`: registry (`ANIMATION_PROPERTY_PATHS` + `get/set` per path with defaults), `resolve*AtTime` (number lerp, colour linear-RGBA lerp, discrete hold), Bezier handles + `graphID` shared curves. TESTS: 0→1 over 1s → 0.5 at midpoint; discrete holds; out-of-range falls back to static.
3.3 `params`: 6 types + channel layouts + `coerce` (snap step, clamp, option check). TESTS: volume 2.0 clamps per max, bad select rejected, colour `#fff` ↔ linear round-trip.
3.4 `effects`: port classic `definitions/*` (blur H/V `sigma/step/direction`, bloom extract→blur→composite, grade LUT/HSL/curves/wheels, glow, etc) + `buildPasses` (σ>10 → step≤4 + iterations, effective σ×√N) + `shader_registry` id→WGSL. TESTS: high blur returns >2 passes; unknown shader id errors with list.
3.5 `masks`: SDF per shape + feather/round/expansion/invert + stroke/shadow, `constant_material_id` link. TESTS: feather 0 vs 0.5 differ only at edge pixels.
3.6 `textgfx`: fonts/gradients/stickers/templates, SRT import (`words` ms→µs), line layout. TESTS: 10-line SRT → 10 segments correct times.
3.7 `audio`: mixer (gain/pan), fades, LUFS loudness, retime pitch-keep. TESTS: 1s fade-in starts silent; -14 LUFS normalise measures within 1dB.
3.8 Playback: clock, A/V sync, loop, playhead scope. TESTS: headless play 3s → ends at duration, no deadlock.
3.9 Save/autosave: debounce 2s, rotation, kill-test. TESTS: kill -9 mid-save → reopen loads previous good + warning.

## Phase 3b — MCP server 
`mcp-server` (depends core only). stdio + `--http --token`. Tools = Actions (§05), resources `opencut://…`, prompts. Writes confirm-gated + `undo_id` + session checkpoint + writer lock. TESTS: in-process `timeline_get→trim→preview→export_start→status complete`; live agent run (Claude/OpenCode) of 5-step job; `doctor` covers MCP reachability. Headless==GUI capability matrix (Resolve `-nogui` lesson: pages/media/timeline/colour/Fusion/render/export all verified both modes).

## Phase 4 — GPUI desktop 
Port `shell.rs` layout, `theme.rs` tokens, `components/*`, `panels/*`. Preview = wgpu surface; timeline gestures → `editor` ops (drag middle=move with `memberTimeOffsets`, edge=trim, scissors=split, right-click menus). Wire `params` → inspector widgets + diamond toggles. Timeline extras: `closegap`, `dragfollow`, `linkage` magnet panel, `rangeselect`, `replacement`, `speedcontrol`, keyframe lane + curve editor. TESTS: `cargo check/build`, theme unit tests (endpoints, alpha, appearance), manual flows A–D from 04 on Win+Mac, perf logs (cold start, first frame, scrub fps).

## Phase 5 — Harden + ship V1 (days 96–110)
Packaging/signing (NSIS/dmg), FFmpeg shared libs + `COPYING/BUILD.md` beside binary, fonts licensed, sample projects, onboarding 60-s job. Docs from 04/05 as user guide + `--help` + MCP reference. Release matrix: clean-VM import→edit→preview→export, 4K smoke, kill-during-save, OFFLINE (unplug → all V1 works), no paywall screen exists. Version + changelog.

```mermaid
gantt
  title V1 critical path
  section Core
  time/model/persist/editor/actions/cli : p1, 2026-01-01, 14d
  section Engine
  media/gpu/compositor/export : p2, after p1, 21d
  section Parity
  animation/params/effects/masks/text/audio : p3, after p2, 30d
  section Surfaces
  mcp-server : p4, after p3, 10d
  desktop GPUI : p5, after p3, 30d
  section Ship
  harden+release : p6, after p4, 15d
```

## V2 mobile (post-V1, no core rewrite)
`apps/mobile-ios` SwiftUI + Metal surface + `apps/mobile-android` Kotlin + JNI + Vulkan surface over same crates. Touch timeline (logic stays in `editor`), share-sheet import/export, phone HW encode. Same trio acceptance per phone + battery/thermal log.

**V1 done when:** desktop + CLI + MCP all do import→trim→caption→export on the SAME folder, undo works everywhere, kill-test passes, offline test passes, 4K offered free.
