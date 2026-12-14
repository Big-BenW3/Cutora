# CutCut — 01 Product Requirements (V1 Desktop+CLI+MCP, V2 Mobile)
> Plain-words first, then exact technical detail. Nothing here is guessed. Web/app facts below come from file surveys of CapCut 9.0.0.3858 Windows (4,032 files, ~1.5 GB), CapCut Web bundles, OpenCut `main` skeleton and `opencut-classic` source files read online. Where CapCut samples were empty, the source is named as `videoeditor.dll` symbol names, not example values.

## 1. Product in plain words
CutCut lets you make a video by placing video pieces, pictures, words, stickers, music and effects on horizontal lanes called the timeline, watching the result in the middle of the screen, then pressing Export to get an MP4 file. It looks and feels like CapCut so you already know where everything is, but every button and every export quality works for free. No purple diamond. No locked 4K. No credits.

Three ways to use the SAME job:
- **Desktop app:** window you click and drag. Windows, macOS, Linux.
- **CLI:** typed commands in a terminal. Same job, no window. For batch night jobs and tests.
- **MCP:** AI helper drives the same job. You watch it edit. You undo with one click.

V2 adds phones (Android + iPhone) later. V1 does not need V2. V2 reuses V1's core.

---

## 2. CapCut system we are cloning in behaviour (not files)

### 2.1 Desktop binaries — what each file does
Survey source: `%LOCALAPPDATA%\CapCut\Apps\<version>\` on Windows 9.0.0.3858, plus `otool -L` on macOS 8.5.0. No code was copied. Sizes are installed sizes.

| File | Size | Job |
|---|---|---|
| `VECreator.dll` | 236 MB | Video engine creator API. Contains ~2,007 QML files (the entire editor UI) as Qt resources. This IS the editor. |
| `cccreator.dll` | 150 MB | Colour correction + caption creator. |
| `lens.dll` | 84 MB | Real-time ML video effects (face, body, background). |
| `videoeditor.dll` | 63 MB | Timeline + render graph core. Exports 31,602 demangled C++ symbols. Symbol names ARE the `draft_content.json` field names (`lvve::Material*`, `lvve::Segment*`, `lvve::Keyframe*`). This is how the draft schema was verified. |
| `libcef.dll` | 218 MB | Chromium Embedded Framework CEF 121.0.0-m121.43 / Chromium 121.0.6167.86. Renders commerce/account/publish surfaces AROUND the editor, not the timeline/player/inspector. Every `.pak` is stock Chromium, no ByteDance strings. |
| `lynx.dll` + `lynx_core_dev.js` | 24 MB | ByteDance Lynx 3.7.0.12 (React-Native equivalent), engine SDK 3400532428. Runs JS views for shop/templates, not timeline frames. |
| `openvino.dll` + NPU plugin | 17 MB | ML inference on Windows (CoreML does this job on macOS). |
| `avcodec-61`, `avformat-61`, etc. | ~30 MB | Custom FFmpeg 6.1+ build. Decode + encode + mux. |
| Qt6 Core/Gui/Quick/Qml/Widgets | ~25 MB | Qt 6.2.2 vendor build `.586`. QML engine that runs the 2,007 editor files. |
| `EffectPlatform.dll` | 1.5 MB | Effect/filter engine loader. |
| `clipflow_sdk.dll` | 1.7 MB | Clip flow logic. |
| `VEAngle/libGLESv2.dll` | 5.7 MB | ANGLE. Renderer speaks GLES, ANGLE translates to Direct3D 11 on Windows. Consequence: shaders are GLSL ES 1.0 mostly, ES 3.0 sometimes. Our wgpu compositor sits at the same level and consumes the same dialect after translation. |

Lesson for CutCut: compete with the QML half (editor), ignore the CEF/Lynx half (shop/account). Do not ship a browser to edit video.

### 2.2 Web build — same engine, different shell
`https://capcut.com/editor` loads:
- `vesdk-lvapi.wasm` / `vesdk-lvapi-opt.wasm` — C++ video engine compiled with Emscripten to WebAssembly, SIMD enabled (+~300% vs non-SIMD for effect loops).
- `libffmpeg.wasm` / `libffmpeg_simd.wasm` — FFmpeg to WASM.
- `editor.*.js` ~3.3 MB — entire editor UI in TypeScript.
Web Lesson: engine and UI are separate. We copy that split: Rust engine + GPUI UI on desktop, same Rust engine + native shells on phone.

### 2.3 QML module map — what screens exist (from QRC resource table)
| QML module | Files | What it is in plain words |
|---|---|---|
| `FunctionPanel` | 463 | Right inspector — per-clip settings editing. |
| `MaterialPanel` | 300 | Left browser — media, audio, text, stickers, effects. |
| `GeneralBizUI` | 231 | Shared widgets: docks, web views, Lynx views, sliders, dialogs. |
| `GeneralBiz` | 227 | Feedback, account, personal page, popups. |
| `HomeScene` | 198 | Launcher / project list / cloud & teams. |
| `TimeLine` | 121 | Timeline. `MainTimeLine`, `MainTimeLineCanvas`, `MainMultiTimelineLayout`, `MainTimelineDraggableListView`, `MainTimelineTabItem` (tabs), `MiniTemplateTimeLine`, `CreateMultiCam`. Per-type renderers for 15 clip types. Subfolders: `closegap/` (ripple delete), `dragfollow/`, `linkage/` (`pc_maintrack_linkage_panel_*` magnet link settings), `rangeselect/`, `replacement/`, `segment/keyframe/`, `segment/speedcontrol/`, `track/header/`, `ai_timeline_generator/view/`, menus `TimeLineMenu`, `BasicEditMenu`, `PrerenderMenu`. |
| `VipBiz` | 56 | Subscription gating. WE DELETE THIS ENTIRE MODULE. No equivalent in CutCut. |
| `Player` | 56 | Preview player + on-canvas handles. |
| `Export` | 41 | Export dialog. |
| `Agent` | 34 | AI chat surface. |

CutCut V1 builds: MaterialPanel + TimeLine + Player + FunctionPanel + Export. HomeScene becomes a simple local project list (no cloud). VipBiz is omitted. Agent becomes MCP (external, not built-in chat).

### 2.4 CapCut Free vs Pro — what we unlock
Observed August–November 2026: Free $0 = cutting, trimming, merging, split, free templates/transitions, free filters/effects, text/stickers, basic audio + free music, 720p–1080p export, basic AI (noise, loudness). Pro ~$7.99/mo or $74.99/yr (region varies, later $19.99/mo listed for AI-heavy tier) = 4K + 60fps where marked Pro, premium templates/effects/fonts/music, camera tracking, auto captions, background remover, motion tracking, AI avatars/generation, 1TB cloud, commercial-use licence, brand kit/teams. Standard keeps paid benefits mobile-only; Pro extends to desktop+web same account. AI generation spends credits even on Pro (e.g. Seedance per-second pricing).

CutCut rule: every editing control and every export quality present in the app is usable and exportable. No `VipBiz`. No credit meter. AI work that needs cloud in CapCut (avatars, generative video) is either local-only (captions via whisper.cpp, background via local matte) or omitted in V1 — never paywalled.

---

## 3. OpenCut system we reuse as reference

### 3.1 `opencut` main — skeleton we copy direction from, not code from
- `Cargo.toml` workspace: `members = ['apps/desktop']`, `# 'crates/*'` commented out. `workspace.package version 0.1.0 edition 2024 license MIT`. `workspace.dependencies gpui = 0.2.2`.
- `apps/desktop/Cargo.toml`: `name opencut-desktop`, `description "OpenCut desktop app, built with GPUI"`, `[[bin]] name opencut-desktop path src/main.rs`, `dependencies gpui workspace`.
- `apps/desktop/src/main.rs`: WSL check FIRST before any GPUI thread spawns — reads `/proc/sys/kernel/osrelease` for `microsoft`, checks `DISPLAY` + `WAYLAND_DISPLAY`, removes `WAYLAND_DISPLAY` if WSL+X11+Wayland (GPUI 0.2.2 needs `xdg_wm_base` v2+, WSLg advertises v1 and panics). Then `Application::new().run`: `Bounds::centered(None, size(px(960),px(600)))`, `WindowOptions{titlebar Some(Title "OpenCut"), window_bounds Maximized}`, `cx.open_window` → `cx.new(Shell::new)` + `observe_window_appearance → refresh`.
- `apps/desktop/src/shell.rs`: `struct Shell{browser,preview,inspector,timeline: Entity<...>}` created ONCE in `new` (not in `render`, so state survives frames). `render`: `div flex flex_col size_full bg foreground` → top `flex h_2_3 border_b border_color [browser|preview|inspector]` → bottom `timeline`.
- `apps/desktop/src/theme.rs`: `SemanticColors` 30+ tokens (background/foreground/card/popover/primary/secondary/muted/accent/destructive/border/input/ring/chart_1..5/sidebar*), `Theme{colors,radius}`, `OnceLock LIGHT/DARK`, `for_appearance`, `oklch(l,c,h)` → `Hsla` via LMS math + `linear_srgb_to_srgb`, tests for black/white endpoints, translucent border/input alpha, appearance selection.
- `apps/web`: TanStack Start + React 19 + shadcn + Base-UI + Hugeicons + Tailwind v4 + Cloudflare plugin. `routes/__root, editor (stub 238 bytes), index`, 50+ `components/ui/*`, `hooks/use-mobile`, `lib/utils`, `routeTree.gen`, `router`, `styles.css`, `vite.config`, `wrangler.jsonc`.
- `apps/api`: Cloudflare Worker stub `src/index.ts` 476 bytes + `wrangler.jsonc`.
- `crates/media/setup/`: `ffmpeg.json` pins FFmpeg **8.1.3 LGPL-2.1-or-later**, source `ffmpeg-8.1.3.tar.xz` SHA `7138d28c...`, prebuilts BtbN `n8.1.3` per platform (win64-lgpl-shared `60a05579...`, winarm64, linux64, linuxarm64). `setup.ts` (Bun): `hostPlatform()` (win32→windows x64→x86_64 etc), `parsePlatform`, `download` + SHA verify + `Bun.write`, `extract` via `System32\tar.exe` on Windows else `tar`, `configureFlags` (`--enable-shared --disable-static --disable-programs --disable-doc --disable-avdevice --disable-avfilter --disable-network --disable-autodetect` + per-OS cross flags: Windows llvm-mingw `mingw32` + `w32threads`, macOS `-arch -mmacosx-version-min=11.0 --install-name-dir=@rpath`, Linux same-arch only, `disable-x86asm` if no nasm), `buildFromSource` (`./configure --prefix + flags`, `make -jN`, `make install`, rm `share/`, move Windows `.lib`, copy `COPYING.LGPLv2.1 LICENSE.md`, write `BUILD.md`), `installPrebuilt`, atomic `destination.partial → rename → .complete` stamp (`prebuilt <sha>` or `source <sha> <flags-hash>`). `moon run media:setup [--from-source|--target]`.
- Stated goals we adopt: Editor API, plugin-first, desktop+mobile+browser from one Rust core, MCP server, headless, scripting tab.

### 3.2 `opencut-classic` — the working editor (parity spec, Next.js 16.1.3 + Bun 1.2.18)
- Root: `apps/web` (Next.js), `apps/desktop` (GPUI in-progress note), `rust/` (see §3.3), `docs/` (`actions.md`, `effects-renderer.md`, `keyframes.md`), `turbo.json`, `docker-compose.yml` (db+redis), `drizzle` migrations, `better-auth`, `upstash`.
- `apps/web/package.json` deps that matter: `mediabunny 1.29.1` (browser decode), `opencut-wasm 0.2.10` (Rust→WASM), `wavesurfer.js 7.9.8` (waveforms), `soundtouchjs` (pitch-keep), `culori` (colour), `zustand 5` (stores), `drizzle-orm + pg/postgres`, `react-hook-form+zod`, `motion`, `radix-ui`, `next-themes`, `sonner`.
- `src/` dirs: `actions animation app auth background blog canvas changelog clipboard commands components core data db diagnostics editor effects env export feedback fonts fps gradients graphics guides hooks masks media panels params preview project rendering retime ripple selection services site sounds speed stickers subtitles text timeline transcription types utils wasm`.
- `core/index.ts` `EditorCore` singleton: owns `timeline command playback scenes project media renderer save audio selection clipboard diagnostics`, calls `registerDefaultEffects/Masks`, `registerTranscriptionDiagnostics`, `playback.bindTimelineScope()`, command reactor prunes empty overlay/audio tracks, `save.start()`. `getInstance/reset`.
- 12 managers in `core/managers/`: `timeline-manager` (20k chars: tracks/elements ops), `playback-manager`, `scenes-manager`, `project-manager` (17k), `media-manager`, `renderer-manager`, `save-manager`, `audio-manager` (18k), `selection`, `clipboard`, `commands`, `diagnostics`.
- Actions layer (`docs/actions.md` + `lib/actions/definitions + types` + `hooks/actions/use-editor-actions` + `stores/keybindings`): `ACTIONS{desc, category: playback|navigation|editing|selection|history|timeline|controls, defaultShortcuts, args}`, keybinding migrations `vN-to-vN+1 + CURRENT_VERSION`, `invokeAction(name,args)` — UI never calls `editor.*` directly. `isActive` tri-state gates handlers.
- Timeline model (`timeline/types.ts`, full text read): `Bookmark{time:MediaTime,note,color,duration}`, `TScene{id,name,isMain,tracks:SceneTracks,bookmarks,createdAt,updatedAt}`, `TrackType video|text|audio|graphic|effect`, `VideoTrack{elements:VideoElement|ImageElement,muted,hidden}`, `TextTrack`, `AudioTrack`, `GraphicTrack{Sticker|Graphic}`, `EffectTrack`, `SceneTracks{overlay:OverlayTrack[],main:VideoTrack,audio:AudioTrack[]}`, `RetimeConfig{rate,maintainPitch?}`, `BaseTimelineElement{id,name,duration,startTime,trimStart,trimEnd,sourceDuration?,animations?:ElementAnimations,params:ParamValues}`, `VideoElement{mediaId,isSourceAudioEnabled?,hidden?,retime?,effects?:Effect[],masks?:Mask[]}`, `Image/Text/Sticker(intrinsicWidth/Height)/Graphic(definitionId)/Effect(effectType)/Audio(buffer?,retime?)`, `UploadAudio{mediaId} vs LibraryAudio{sourceUrl}`, `MASKABLE video|image|graphic`, `RETIMABLE video|audio`, `VISUAL video|image|text|sticker|graphic`, `Create*` variants (Omit id), drag state/views, `DropTarget{trackIndex,isNewTrack,insertPosition,xPosition,targetElement}`, `ComputeDropTargetParams{elementType,mouseX/Y,tracks,playheadTime,isExternalDrop,elementDuration,pixelsPerSecond,zoomLevel,verticalDragDirection,startTimeOverride,excludeElementId}`.
- `timeline-store.ts` (zustand persist): `snappingEnabled, rippleEditingEnabled, expandedElementIds:Set`, toggles, partialize persists only toggles.
- Renderer: `services/renderer/` (`canvas-renderer, canvas-utils, compositor/, effect-preview, gpu-renderer, mask-feather, nodes/, resolve 11k, scene-builder 7.6k, scene-exporter`). `effects-renderer.md`: TS `EffectDefinition{type,name,keywords,params,renderer:{passes|buildPasses}}`, `resolveEffectPasses` always (never read `.passes` direct), `gpuRenderer.applyEffect()` per pass `{shader,uniforms}`, Rust `shader_registry.rs` maps id→precompiled WGSL pipeline, SDF + feather in Rust modules. Auto uniforms `u_texture, u_resolution`; extra from `uniforms()`. Sampling: fixed ±30 texels covers σ~10, `u_step` spacing ×4 covers ±120 + bilinear, big blur = step ≤4 + multi-iteration H+V via `buildPasses`, effective σ = per-pass σ × √iterations. `copy_external_image_to_texture()` is the canvas→GPU boundary, top-left origin assumed. Fallback: `passes.length==0 || !gpuAvailable → return source`.
- Keyframes (`docs/keyframes.md`): model `BaseTimelineElement.animations?:{channels:Record<path, Number|Color|Discrete>}`, registry `property-registry.ts` + `ANIMATION_PROPERTY_PATHS`, resolver `resolve*AtTime` (fallback to static), renderer calls resolve before draw, UI `useKeyframedNumberProperty/useKeyframedColorProperty` + `KeyframeToggle`. Add-property checklist: path → registry entry (`valueKind, defaultInterpolation, numericRange?, supportsElement, getValue (with defaults), setValue (cast after coerce)`) → resolve call in node → UI hook swap + toggle + `onReset→commitValue`.
- Export (`export/`): `EXPORT_QUALITY_VALUES low|medium|high|very_high`, `EXPORT_FORMAT_VALUES mp4|webm`, `ExportOptions{format,quality,fps?:FrameRate,includeAudio?}`, `ExportResult{success,buffer?,error?,cancelled?}`, `ExportState{isExporting,progress,result}`, mime/extension helpers, `downloadBuffer` via Blob URL.
- `params/index.ts` (full text read): `ParamValue number|string|boolean`, `ParamValues`, `ChannelValueKind scalar|discrete`, `ChannelEasingMode independent|shared`, `LinearRgba`, `ChannelComponentDefinition{key,valueKind,defaultInterpolation}`, `LeafChannelLayout{kind:leaf,component,easingMode,decompose,compose}`, `CompositeChannelLayout{components,easingMode,decompose,compose}`, `NUMBER/BOOLEAN/STRING/COLOR_CHANNEL_LAYOUT` (colour = composite r/g/b/a shared, sRGB↔linear via `culori` + clamp), `ParamDefinition` ×6 (number{min,max?,step,displayMultiplier?,unit?,shortLabel?}, boolean, color, select{options}, text, font + `keyframable?, dependencies?`), `getParamChannelLayout/ValueKind (number|color|discrete)/DefaultInterpolation/NumericRange/coerceParamValue (snapToStep, clamp, option check)`.
- `rust/`: `README` (`#[export]` macro → native no-op or `wasm_bindgen(js_name=camelCase)` with `--features wasm`, desktop uses crates directly, `cargo test -p <crate>`), `crates/{bridge,compositor,effects,gpu,masks,time}`, `wasm/` (`wasm-pack`, `cargo-watch`, `bun run build:wasm`, `bun link opencut-wasm`, `bun dev:wasm`, switch back via `bun add`).
- `rust/crates/gpu/src/lib.rs`: `mod context`, `GpuContext`, `wgpu` re-export, `GPU_TEXTURE_FORMAT Bgra8Unorm`, `FULLSCREEN_SHADER_SOURCE include_str! shaders/fullscreen.wgsl`, `GpuError{AdapterUnavailable,RequestDevice,CreateSurface,UnsupportedSurfaceFormat}`. `context.rs` 25,913 lines device/textures/passes.

### 3.3 What we take vs skip
Take: EditorCore manager split, Actions indirection, SceneTracks model, MediaTime ticks, params schema, effect `passes|buildPasses` + registry, SDF/feather in Rust, keyframe 3-layer, FFmpeg pin + atomic cache, atomic project save, empty-lane pruning. Skip: Next.js/Drizzle/Better-Auth/Upstash/Cloudflare backend, mediabunny/wavesurfer/soundtouchjs browser stack (replaced by FFmpeg/cpal/rubato native), Vercel/fal.ai sponsors, template shop/cloud.

---

## 4. CutCut V1 scope (must ship) and V2 (later)

**V1 desktop must:** import video/image/audio; lanes main/overlay/text/sticker/graphic/effect/audio; trim/split/move/delete/copy/paste/duplicate; ripple closegap; magnet snap; zoom (view only); mute/hide/lock; retime 0.25–4x + freeze + reverse + pitch-keep flag; volume + fades; text (font/size/colour/border/background/shadow/spacing + SRT import); stickers/shapes; transitions (fade/dissolve, is_overlap fit check); filters + colour (brightness/contrast/saturation/hue/temp + HSL bands + curves + wheels + LUT); chroma key; masks (circle/rect/linear/mirror/heart/star + feather/round/expansion/invert + stroke/shadow); keyframes for every registered path (number/color/discrete, line/bezier/hold); playback + audio mix; export MP4/WebM low→very_high + progress/cancel; undo/redo; autosave + `.bak`; CapCut `draft_content.json` import.

**V1 CLI must:** `new/open/list/inspect/probe/import/trim/split/move/effect-add/keyframe-set/preview/doctor/export/undo/redo` with `--json` + NDJSON progress + exit codes.

**V1 MCP must:** resources `opencut://project|scenes|media`, read tools (project/timeline/element/playhead/media/probe/effect/keyframe/export_status), write tools (import/add/delete/trim/split/move/track/effect/keyframe/render_frame/export_start/cancel), all writes undoable + confirm-gated + session checkpoint.

**V2 mobile:** same core, SwiftUI (Metal wgpu surface) + Jetpack (Vulkan + JNI bridge) shells, touch timeline, share-sheet import/export, phone HW encode. No GPUI on phone. No core rewrite.

**Explicit non-goals V1:** accounts, cloud sync/teams, template store, generative video, web editor. Local transcription (whisper.cpp) allowed; cloud AI omitted.

## 5. Done definition (testable)
1. 2-min phone clip → cut 3 parts → words + music → MP4 plays on phone (desktop).
2. Same folder driven by CLI only → same duration ±1 frame.
3. Same folder driven by MCP (`timeline_get→trim→preview_render_frame→export_start`) → same timeline.
4. Kill mid-save → reopen gets last good version.
5. Unplug internet → all V1 features still work. 4K export offered with no payment screen.

```mermaid
flowchart LR
  A[Media files] --> B[assets + materials pool]
  B --> C[Tracks + segments + keyframes]
  C --> D{Preview or Export?}
  D -->|Preview| E[Screen]
  D -->|Export| F[MP4/WebM]
  G[Desktop/CLI/MCP Actions] --> C
```
