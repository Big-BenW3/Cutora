# CutCut — 03 Tech Stack and Build Components (Full Detail)
> Plain words first, then exact versions, files, and build commands. No guessing: versions below are the ones observed in OpenCut repos and CapCut installs surveyed.

## 1. Stack table — what, which version, why
| Job | Choice + version | Why in plain words |
|---|---|---|
| Language | Rust edition 2024, workspace resolver 3 | One language for speed + safety. Same code for window, typing, AI. |
| Computer window | GPUI 0.2.2 (`gpui = "0.2.2"`, `Cargo.lock` committed) | Pure-Rust UI that shares GPU textures with compositor with no copy. Metal macOS, Win32+DirectWrite Windows, Vulkan/Blade + Wayland+X11 Linux. Young — we build missing widgets ourselves. Desktop-only (no phone). |
| Typing | `clap` 4.x derive | Turns `cutcut trim --at 7s` into checked structs + `--help` + `--json`. |
| AI | `rmcp` (Rust MCP SDK), stdio + Streamable HTTP | Speaks MCP 2026-07-28 + legacy `initialize`. Tools/resources/prompts. |
| Draw | `wgpu` (matches `gpu` crate), WGSL shaders, `Bgra8Unorm` surface | Same level as CapCut ANGLE GLES target. One dialect after translation. |
| Video/sound files | FFmpeg **8.1.3 LGPL-2.1-or-later shared** (NOT static) | Plays almost everything, fast, hardware chips. Pinned + SHA (see §3). |
| Sound out | `cpal` | Plays sound on any OS. Offline mix for export separate path. |
| Words | `cosmic-text` | Lays out titles/captions, many fonts, correct spacing, path typesetting later. |
| Shapes/logos | `resvg` (+ `tiny-skia`) | SVG stickers sharp at any size. |
| Project files | `serde` + `serde_json` + `jsonschema` version gate | Reads/writes 4 JSON files, refuses newer major with clear error. |
| Async jobs | `tokio` (multi-thread, channels for progress/cancel) | Export/preview run in background, UI stays alive. |
| IDs/time | `uuid` v4 upper-case 4th-group-lower (CapCut shape, e.g. `4144E7FB-68AD-46d2-…`), `time` crate int µs | Compatible IDs for import, no float drift. |
| Build runner | `moon` + `proto` (`.prototools` pins Rust + Node/Bun) | Same command everywhere: `moon run desktop:dev/check/build`, `media:setup`. |
| Tests | `cargo test`, `cargo nextest` (CI), `vitest` parity reference, MCP `858-collected`-style harness later | Headless first, UI last. |

NOT used: Electron/CEF/Lynx for editor (heavy, CapCut lesson), cloud AI (breaks free rule), GPL `libx264` static (would force GPL — use shared LGPL + system encoders).

## 2. Workspace layout — every box, every file it owns
```
cutcut/
  Cargo.toml                  # [workspace] resolver 3, members apps/desktop,apps/cli,apps/mcp,crates/*
                              # [workspace.package] version 0.1.0 edition 2024 license MIT
                              # [workspace.dependencies] gpui 0.2.2, wgpu, clap, rmcp, tokio, serde...
  .prototools                 # rust + bun pins (proto use installs)
  .moon/workspace.yml + toolchains.yml
  apps/desktop/
    Cargo.toml                # name cutcut-desktop, bin src/main.rs, gpui workspace
    src/main.rs               # WSL Wayland strip FIRST, then Application::run, 960×600 centred, Maximized, observe appearance→refresh
    src/shell.rs              # struct Shell{browser,preview,inspector,timeline: Entity} created ONCE in new(), render top h_2_3 [browser|preview|inspector] + bottom timeline
    src/components/{badge,button,context_menu,label,resizable,separator,mod}.rs
    src/panels/{browser,preview,inspector,timeline,mod}.rs  # Preview owns wgpu surface; Timeline owns gestures
    src/theme.rs              # SemanticColors 30+ tokens, OnceLock LIGHT/DARK, oklch()→Hsla, tests
    moon.yml                  # desktop:dev=cargo run, check=cargo check, build=cargo build --release
    README.md                 # platform deps (below)
  apps/cli/src/main.rs        # clap commands → EditorAPI, NDJSON progress, exit codes
  apps/mcp/src/main.rs        # rmcp server, stdio default, --http --token optional, tool registry
  crates/
    time/src/{lib,ticks}.rs   # MediaTime(i64 µs), round_to_frame, fps tables 24/25/30/50/60
    model/src/{project,scene,track,segment,material,keyframe,param}.rs
    persist/src/{load,save,atomic,capcut_import,validate}.rs
    editor/src/{commands,bus,undo,timeline_ops,snap,ripple,retime,groups,reactor}.rs
    animation/src/{registry,resolve,interp}.rs
    actions/src/{definitions,keybindings,migrations}.rs
    params/src/{definition,channel,coerce}.rs  # port of classic params/index.ts
    media/src/{ffmpeg,probe,decode,seek,thumbs,waves,proxy,hw}.rs + build.rs (finds .cache/media)
    gpu/src/{context,texture_pool,surface,fullscreen.wgsl}.rs  # GpuContext, GPU_TEXTURE_FORMAT, GpuError{AdapterUnavailable,RequestDevice,CreateSurface,UnsupportedSurfaceFormat}
    compositor/src/{scene_builder,nodes,effect_preview,mask_feather,resolve,scene_exporter}.rs
    effects/src/{definitions/index,resolve_passes,shader_registry}.rs
    masks/src/{sdf,feather}.rs
    textgfx/src/{fonts,gradients,stickers,templates}.rs
    audio/src/{mixer,fades,loudness,retime}.rs
    export/src/{job,encode,mux,progress}.rs
    plugins/src/ (V1 stub: trait + wasm host behind feature)
    mcp-server/src/{tools,resources,prompts,session,confirm}.rs
  .cache/media/ffmpeg-8.1.3-<os>-<arch>/  # include/ lib/ (bin/ .lib on Windows) + COPYING + BUILD.md + .complete
```

Platform deps for `apps/desktop` (from upstream README, keep verbatim):
- macOS: Xcode CLT (Metal).
- Windows: none extra (Win32 + DirectWrite).
- Linux: `libvulkan1` + drivers, `libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev libfontconfig-dev`, C toolchain, `cmake`.
- WSL2: XWayland auto; GPUI needs `xdg_wm_base` v2–5, WSLg advertises v1 → our `main.rs` strips `WAYLAND_DISPLAY` first statement before any thread spawns (unsafe, documented).

## 3. FFmpeg subsystem — down to the binary
`crates/media/setup` ports OpenCut `setup.ts`:
- `ffmpeg.json`: `{version 8.1.3, license LGPL-2.1-or-later, source{url https://ffmpeg.org/releases/ffmpeg-8.1.3.tar.xz, sha256 7138d28c…}, platforms{windows-x86_64{url BtbN n8.1.3-win64-lgpl-shared-8.1.zip, sha 60a05579…}, windows-aarch64, linux-x86_64, linux-aarch64}}`.
- `setup` steps: `hostPlatform()` (win32→windows, darwin→macos, linux + x64→x86_64/arm64→aarch64) → `parsePlatform --target` → `key=os-arch` → pick prebuilt or `--from-source`/cross → `stamp = prebuilt <sha> | source <sha> <flags-hash>` → if `.complete` matches, exit → else `staging=destination.partial` (rm+mkdir) → `download` (fetch, `arrayBuffer`, SHA verify, `Bun.write`/`fs write`) → `extract` (`System32\tar.exe -xf` on Windows to avoid Git-Bash `C:` host bug, else `tar`) → `buildFromSource` if needed (`./configure --prefix + flags`, `make -j$(nproc)`, `make install`, rm `share/`, Windows move `bin/*.lib→lib/`, copy `COPYING.LGPLv2.1 LICENSE.md`, write `BUILD.md` with exact flags) → `rename built→destination`, `rm staging`, write `.complete`.
- `configureFlags(target,host)` base: `--enable-shared --disable-static --disable-programs --disable-doc --disable-avdevice --disable-avfilter --disable-network --disable-autodetect` + Windows (`--target-os=mingw32 --arch=<arch> --cross-prefix=<arch>-w64-mingw32- --enable-cross-compile --disable-pthreads --enable-w32threads`, needs `llvm-mingw` `clang` on PATH, built FROM Linux) + macOS (`--install-name-dir=@rpath --extra-cflags="-arch <arm64|x86_64> -mmacosx-version-min=11.0"` + cross flags, needs Mac) + Linux (same-arch only) + `disable-x86asm` + warn if no `nasm` (slower decode).
- `build.rs` finds `.cache/media/ffmpeg-<ver>-<key>/lib` (rpath on Mac, DLL dir on Windows, `LD_LIBRARY_PATH`/rpath on Linux). Missing → error tells user `moon run media:setup`.
- Runtime: `media::probe` (streams, ticks for exact duration — NOT container rounded), `decode` (packet→frame, HW first: NVENC/VideoToolbox/MediaCodec via ffmpeg, fallback software), `seek` (keyframe + discard), `thumbs` (exact tick), `waves` (peaks array, like `audios.wave_points`), `proxy` (720p edit copy for 4K). LGPL duty: ship shared `.dll/.so/.dylib` + `COPYING` + `BUILD.md`, keep GPL filters out.

## 4. GPU/compositor/effects/masks — down to the shader
- `gpu::GpuContext`: adapter → device+queue, `Bgra8Unorm` surface, `texture_pool` (reused, no per-frame alloc), `fullscreen.wgsl` blit. Errors typed (`AdapterUnavailable` etc), `initializeGpu()` once, `gpuAvailable` flag → TS/Rust fallback returns source canvas unchanged + warns.
- `compositor::scene_builder`: input `SceneTracks + playhead T` → active segments (target contains T) → per-segment `animation::resolve_all(localTime)` → per-effect `effects::resolve_passes(def,params,W,H)` → ordered node list (video base → overlays → text/sticker 14000-band → effects by `render_index`) → `effect-preview` for UI thumbs, `mask-feather` (SDF→blurred alpha) for masked cut-outs.
- `effects::definitions`: each `{type,name,keywords,params[{number/boolean/colour/select}],renderer:{passes[]|buildPasses}}` (port classic `lib/effects/definitions/*.ts`). `resolveEffectPasses` ALWAYS (never read `.passes` direct). Pass `{shader: "gaussian-blur", uniforms:{sigma,step,direction}}` → `shader_registry.rs` id→precompiled WGSL pipeline. Auto uniforms `u_texture,u_resolution` injected; rest from `uniforms()`. Multi-pass: blur H+V, bloom extract→blur→composite. Dynamic: `buildPasses` returns N iterations; effective σ = per-pass σ × √N, `u_step≤4` (larger bands), bilinear smooths gaps.
- `masks::sdf`: shape (circle/rect/linear/mirror/heart/star) → signed distance → `feather` blur + `roundCorner` + `expansion` + `invert` → alpha. Keyframes point at `constant_material_id`, not mutable `id`.
- `textgfx`: `cosmic-text` layout (font path/id, size, spacing, path typesetting later), `resvg` stickers, gradient fills. Canvas import `copy_external_image_to_texture()` = browser/canvas→GPU boundary, top-left origin assumed — validate on shader change.
- Preview vs export share compositor: preview → wgpu surface texture; export → offscreen texture → FFmpeg encoder. `applyEffectPasses{source,W,H,passes[{shader,uniforms[{name,value:number[]}]}]}` serialises numbers as `[n]` (matches classic `normalizeUniformValue`).

```mermaid
flowchart LR
  D[FFmpeg decode] --> T[Texture pool]
  A[animation resolve] --> S[Scene builder]
  T --> S
  S --> E[effects passes]
  S --> M[masks/textgfx]
  E --> G[wgpu pipelines]
  M --> G
  G --> V[Surface PNG]
  G --> X[Offscreen → Encode]
```

## 5. Audio/text/export boxes
- `audio`: `cpal` out (preview) + offline mix (export). `fades{in/out µs}`, `loudness{target LUFS}`, `sound_channel_mapping`, `retime{rate,maintainPitch}` (resample + pitch-keep, port of soundtouch idea natively). Wave peaks cached at import.
- `textgfx` registries mirror classic `fonts/gradients/stickers/text_templates` + SRT import (words ms-relative) + local ASR later (whisper.cpp, not cloud).
- `export`: `ExportOptions{format mp4|webm, quality low|medium|high|very_high, fps?, includeAudio?}`, `ExportResult{success,buffer?,error?,cancelled?}`, job with progress channel + cancel flag, mux via FFmpeg `avformat`. Same compositor, offscreen target.

## 6. Under the hood — why this scales
Dependency arrows point down only; `model` has zero I/O/GPU/FFmpeg types so tests run in milliseconds. New effect = 1 TS/Rust definition + 1 `.wgsl` + 1 registry line → desktop/CLI/MCP inherit. New property = 1 `params` entry + channel layout → inspector/CLI/MCP validate via same `coerce`. Frame cache + texture pool + worker decode = scrubbing without re-decode. Atomic saves + version gate = no half-files, no silent upgrades.
