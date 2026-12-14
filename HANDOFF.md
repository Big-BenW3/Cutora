# Cutora — Handoff & Contributor Onboarding

**Last updated:** Phase 6 (desktop UI + website) in progress
**Repo:** `https://github.com/Big-BenW3/Cutora.git`
**License:** MIT · FFmpeg 8.1.3 LGPL subprocess (never linked)

> This document is the honest state of the project and what needs work next.
> Nothing here is marketing. If you are a contributor, **start here**.

---

## 1. One-paragraph summary

Cutora is a free, offline timeline video editor: one Rust core (`Editor::dispatch`
as the single mutation throat) driving three surfaces — a GPUI desktop app, a
headless CLI (`cutora`), and an MCP stdio server (`cutcut-mcp`). The engine is
complete and tested for V1 feature scope (effects, masks, colour, transitions,
multi-camera, optical flow, export 4K/8K, captions, audio enhancement). What is
**not** finished is the desktop UI (functional panels exist, styling is rough)
and everything that comes after polish: hardening, cross-platform builds
(Linux/macOS), and stable releases.

---

## 2. Current state — what works today

| Area | State | Notes |
|---|---|---|
| Core engine (time/model/persist/editor/actions) | **Complete** | frame-quantised µs, atomic save (`*.tmp → fsync → rename → .bak`), undo/redo shared across surfaces |
| Media (FFmpeg subprocess) | **Complete** | probe, exact-seek decode, `minterpolate` optical flow, audio decode |
| Effects / colour / masks | **Complete** | grade (exposure/brightness/contrast/saturation/warmth/temperature/tint), sharpen, denoise, vignette, mosaic, HSL curves, `.cube` LUT, chroma-key, background, blur, bloom, 6 mask shapes + feather + keyframes |
| Transitions | **Complete** | dissolve, wipe (4 directions), fade-black/white; abutment-validated, handle-clamped on trim/split |
| Multi-camera | **Complete** | groups, angles, switches, sync-offset, audio cross-correlation (`sync_offset_samples`), mix follows active angle |
| Export | **Complete (engine)** | MP4/WebM, 720p→8K, sizes, lanczos + AI upscaler pipeline, audio mux, NDJSON progress, delete partials on cancel |
| Text / captions | **Complete (engine)** | 6 animated templates (pop/fade/slide/slide-left/bounce/typewriter), SRT import, whisper JSON parser for auto-captions |
| Audio enhance | **Complete (engine)** | denoise (afftdn args), voice change (asetrate chain), vocal isolation (pure-DSP centre extraction), TTS (espeak-ng/piper), audio extract |
| CLI | **Complete & tested** | all creator + Phase 5 commands, `--json`, exit codes 0/2/3/4 |
| MCP server | **Complete & tested** | full tool catalogue, confirm-gated writes, resources, prompts |
| Desktop app | **Functional, unpolished** | real `Editor` session in the shell, dispatch/undo wired; panels exist but styling is not finished quality |
| Website | **Rebuilt, functional** | landing (grid-floor hero, scrollytelling, dashboard mock, dev cards) + docs with live search; works, needs design polish |
| Tests | **282 passing** | see §6 for the exact known failures |
| Clippy | **0 errors** | pre-existing `missing-docs` warnings only |

**Binary names (known inconsistency — see §5, item A):**
the CLI is `cutora`, but the MCP and desktop binaries are still `cutcut-mcp`
and `cutcut-desktop`. The website/docs already say `cutora-mcp` /
`cutora-desktop`. One rename pass makes everything consistent.

---

## 3. What is NOT done (contributors wanted)

Ordered by impact. Items 1–2 are blocked on design work and are the biggest
win for a contributor with frontend taste.

### 1. Desktop UI styling & finishing  ← **main gap**
The GPU panels work (live editor state, dispatch, undo, timeline gestures);
what's missing is *design quality*. The full spec is in
`PHASE6-UI-PLAN.md` and the visual reference is in `design/`.

Concretely:
- `apps/desktop/src/shell_gui.rs` — panels are functionally correct but visually bare: real brand theming (light `#FFFFFF` + `#E6007A`, dark `#0A0A0B` + `#FF2D9A`), consistent spacing/radius tokens, typography (Inter / Germania One display), hover/focus/active states, keyboard shortcuts, panel resize gutters.
- Timeline lane rendering: waveforms, thumbnails, keyframe diamonds, transition handles, drag previews, snapping affordances.
- Inspector: collapsible sections, contextual tab sets per selection type, sliders with numeric entry + keyframe toggles, colour pickers.
- Media browser: drop zone polish, grid thumbnails from FFmpeg, context menus.
- Home/splash/onboarding/tutorial flow per `PHASE6-UI-PLAN.md` (2 onboarding screens + 3-step tutorial).
- Website-and-desktop visual consistency (shared tokens).

If you are a designer/frontend engineer, this is where you should start.
`design/Cutora – Desktop UI.html` is the intended target look.

### 2. Cross-platform GUI verification
Only Windows has been used for development.
- Linux: GTUI/Wayland/X11 window opens, fonts, GPU path (wgpu Vulkan/MGL).
- macOS: window, fonts, retina/DPR, permissions.
- Track as issues; the CPU compositor is the fallback path everywhere.

### 3. Hardening
- `unwrap()`/`expect()` sweep in production code (tests exempt) — workspace lints
  already warn (`unwrap_used`, `expect_used`); close them out.
- Error paths: every failure must remain `{cause, fix}` typed, no panics on
  malformed input. Fuzz-ish tests for `parse_cube`, SRT, whisper JSON, draft import.
- Filesystem edge cases: read-only job dirs, path length limits, unicode names,
  concurrent sessions (`.lock`), disk-full during export/save.
- Long-run stability: 1h+ export soak, undo stack growth, memory (export must
  stay flat — streaming design exists, verify with a large timeline).
- Input validation of user-supplied params through all three surfaces (CLI flags,
  MCP JSON, GUI widgets) — dispatch-time validation exists; verify parity.

### 4. Testing gaps
- Real-ffmpeg end-to-end: fixtures generated with `lavfi`, probe/decode/export
  verified end-to-end. Currently unit-level only. Add `tests/` integration
  fixtures and skip cleanly when ffmpeg is absent (`which_ffmpeg()` pattern exists).
- GPU-preview-render e2e (desktop on a machine with a display).
- MCP protocol conformance: tools/list ↔ catalogue, confirm flow, error codes.
- CLI golden-output tests (`--json` shapes) to lock the surface contract.
- Cross-platform CI matrix (ubuntu-latest, macos-latest, windows-latest).

### 5. Releases & distribution
- Tag `v1.0.0`, release binaries: CLI, MCP, desktop (per-OS zips/tarballs).
- FFmpeg LGPL notice + COPYING in every archive (FFmpeg is subprocess-only, and
  this must be documented in the release).
- Optional: `render.yaml` for the MCP server as a Render background worker
  (stdio proxy) — the desktop app is a downloadable binary, never a Render service.
- Enable GitHub Releases + update the website download links.

---

## 4. Repo map

```
crates/
  cutora-time/     µs time, FPS, frame quantisation
  cutora-model/    pure types: project, scene, segment, materials, keys
  cutora-persist/  atomic save, validate, lock, legacy draft import
  cutora-editor/   Editor::dispatch (single throat), Command enum, undo stack
  cutora-actions/  named actions → Command (mirrors CLI/MCP/desktop)
  cutora-media/    FFmpeg subprocess: probe/decode/audio/interpolate
  cutora-gpu/      wgpu backend for the desktop preview surface
  cutora-effects/  effect catalogue + CPU kernels (grade/blur/bloom/chroma/…)
  cutora-masks/    mask shapes + feather
  cutora-compositor/ scene builder, effect/mask stacks, CPU composite
  cutora-export/   rawvideo encode, mux, WAV, upscale pipeline
  cutora-animation/ keyframe resolution
  cutora-audio/    mixer, fades, loudness, retime, enhance, sync
  cutora-textgfx/  bitmap text, SRT, whisper JSON, animated templates
  cutora-params/   param definitions (shared inspector registry)
apps/
  cli/     cutora            (headless CLI, clap)
  mcp/     cutcut-mcp        (MCP stdio server)
  desktop/ cutora-desktop    (GPUI app; lib + bin)
website/   docs pages + landing (site.css/site.js/docs.js)
design/    UI reference HTML + brand boards
```

**Architecture rule:** no surface touches `tracks.json` directly. They build a
`Command` and call `Editor::dispatch`, which validates → quantises to frames →
mutates → pushes undo → prunes empty lanes → recomputes duration → saves
atomically → broadcasts `TimelineChanged`. Keep this or the project loses its
reason to exist.

---

## 5. Known issues & decisions to make

| # | Issue | Why it matters | Suggested |
|---|---|---|---|
| A | Binary names: `cutcut-mcp` / `cutcut-desktop` vs site's `cutora-*` | site commands don't run as written; inconsistent branding | Rename both to `cutora-mcp` / `cutora-desktop` (3 small Cargo/clap edits + docs). Was deliberately paused pending an explicit decision. |
| B | Desktop UI quality | The named gap above. Highest contributor value. | Follow `PHASE6-UI-PLAN.md` + `design/`; keep the dispatch-only rule. |
| C | 2 persist tests fail in the build sandbox only (`PermissionDenied` writing `*.tmp` under `%LOCALAPPDATA%\Temp`) | They pass on a real machine; CI must use a writable TMPDIR | Nothing to fix in code; document in CI setup. |
| D | No real-ffmpeg e2e yet | Export correctness is unit-tested only | `lavfi` fixtures + skip-if-absent pattern. |
| E | Em dashes swept on landing only | style consistency | Sweep docs when convenient (`grep -n "—" website/docs/`). |
| F | `target/` bloat (~9.6 GB debug) | disk-full build failures on contributors' machines | add `target/` to `.gitignore` (already), document `cargo clean -p cutora-desktop` / delete `*.pdb` in CONTRIBUTING. |
| G | Templates & AI generation intentionally deferred | documented as later-phase, not forgotten | track as separate issues. |

---

## 6. Test status (as of this handoff)

```
cargo test --workspace   → 282 pass; 2 fail (sandbox-only, see C above)
cargo clippy --workspace --all-features → 0 errors (missing-docs warnings)
cargo check  --workspace --all-features → clean
```

The 2 sandbox failures:
```
cutora-persist/tests/atomic.rs:  atomic_save_overwrite_keeps_bak
                                   atomic_save_into_empty_dir_works
```
Both are `PermissionDenied` writing `project.json.tmp-*` in `%LOCALAPPDATA%\Temp`
— a restriction of the automated build sandbox, not a code defect. Verify on
your machine with:
```
cargo test -p cutora-persist
```

Local GUI smoke test:
```
cd Cutora
cargo run -p cutora-desktop --features gui
```
Works on Windows with Intel HD 4000-class graphics. On Linux/macOS you need a
display + GPU toolchain (wgpu).

---

## 7. How to contribute

1. **Pick an item from §3.** UI work: item 1. Reliability: item 3. Releases: item 5.
2. **Branch** off `master` (local convention; no push yet from automation).
3. **Keep the throat:** all mutations through `Editor::dispatch`. No surface-specific edits.
4. **Test:** `cargo test --workspace` green (modulo §6 note C), clippy clean.
5. **Style:** Conventional Commits (`feat(scope): …`), no `Co-authored-by`.
6. **Docs:** update `website/docs/` and the relevant `*/README.md` when a
   surface changes. `website/DESIGN.md` holds the design tokens.
7. **Brand:** light `#FFFFFF` + `#E6007A`, dark `#0A0A0B` + `#FF2D9A`.
   Zero `capcut|vipbiz|purple` references. Zero `Co-authored-by` trailers.

Build release binaries (when §3.5 is reached):
```
cargo build --release -p cutora          # CLI
cargo build --release -p cutora-mcp      # MCP  (see §5 A for name)
cargo build --release -p cutora-desktop --features gui
```

---

## 8. Roadmap to 1.0

1. **UI finish** (§3.1) — desktop polish to `design/` spec; contributors.
2. **Hardening pass** (§3.3) — panic-free production code, error audit, soak.
3. **Cross-platform CI** — Linux + macOS runners, GUI smoke where display exists.
4. **Real-ffmpeg e2e + CLI/MCP golden tests** (§3.4).
5. **Rename binaries** (§5 A) — one commit, docs + site in the same commit.
6. **Tag v1.0.0 + release archives** (§3.5) — with FFmpeg notice and COPYING.
7. **Website download links + optional Render worker** for MCP.

Nothing in 1–7 requires new architecture. The engine is done; the remaining
work is polish, verification, and distribution.