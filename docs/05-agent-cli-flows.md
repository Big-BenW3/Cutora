# CutCut — 05 Agent Flows (MCP) and CLI Flows (Full Detail)
> Plain words first, then every tool, every command, every byte that moves. Same brain for clicks, typing, AI.

## 1. Uniformity rule (the sentence that prevents divergence)
Desktop widgets, CLI subcommands, MCP tools NEVER touch `tracks.json` directly. They build an `Action` (e.g. `{type:"TrimClip", id:"clip-001", start:6500000}`) and call `EditorAPI.dispatch`. `editor/` validates via `params/coerce`, quantises time to frames, prunes empty lanes, recomputes duration, pushes undo, saves atomically, emits `TimelineChanged`. Classic OpenCut enforced this as `invokeAction` vs `editor.*` direct; we enforce it in Rust types (UI crates cannot import `persist::write`).

```
Desktop(GPUI) ─┐
CLI(clap) ─────┼─→ Action → CommandManager → editor ops → save → broadcast
MCP(rmcp) ─────┘                                    ▲ undo stack ▲
```

## 2. MCP server — binary, transport, files
- Binary: `cutcut mcp`. Depends ONLY on `model/editor/media/export/audio/animation/params` — never on `apps/desktop` GPUI types, so it runs headless. One Rust core, headless session per connection (Blender-MCP lesson: shared GUI blocks parallel agents; we give each session its own project handle + frame cache).
- Transport: stdio default (`cutcut mcp` with JSON-RPC over stdin/stdout for Claude/OpenCode/Cursor). `--http --port 8931 --token <rand>` enables Streamable HTTP (`/mcp`, `POST` tools/call, `GET` SSE progress). Localhost bind default; `0.0.0.0` requires explicit flag + token. No auth file in repo (OAuth creds live outside config, like OpenCode MCP).
- Discovery: `opencut://project`, `opencut://project/scenes/{id}`, `opencut://media/{id}` resources; prompts `summarize_project`, `suggest_cuts`, `caption_fix`.
- Context cost note (Blender-MCP lesson): CLI cheaper (0 tokens until `help`), MCP ~5k schemas per request. Our tools return IDs + small patches, PNGs to files the agent opens only if needed (not inline always).

### 2.1 Tool catalogue (mirrors Actions 1:1, typed with JSON Schema)
**Read (always on, no confirm):**
- `project_open{path}→{id,name,canvas,fps,duration}`, `project_save→{ok,rev}`, `project_list_scenes→[{id,name,isMain}]`, `scene_add{name}`, `scene_switch{id}`, `scene_duplicate{id}`
- `timeline_get{scene?}→{tracks[{id,type,muted,hidden,elements[{id,name,start,duration,type}]}]}`, `element_get{id}→full segment+material+keyframes`, `playhead_get/set{t}`
- `media_list→[{id,type,path,width,height,duration}]`, `media_probe{id}→{streams,ticks,waveform:true,thumb:true}`, `media_import{path,link:false}→{id}` (copies to `assets/`, default; `link:true` only with `--allow-link`)
- `effect_list→[{type,name,params[]}]`, `keyframe_list{clip}→[{property,points}]`, `export_status{job}→{pct,eta,output?}`, `doctor→{ffmpeg,gpu,fonts,project}`

**Write (confirm-gated, undoable, return `undo_id` + `rev`):**
- `element_add{track,type,mediaId?,at?,duration?}`, `element_delete{id}`, `element_trim{id,start?,end?}`, `element_split{id,at}`, `element_move{id,to,track?}`, `track_add{type}`, `track_remove{id}`
- `effect_apply{clip,effectType,params}`, `effect_remove{clip,effectId}`, `keyframe_set{clip,property,at,value,curve?}`, `keyframe_remove{clip,property,at?}`
- `preview_render_frame{at,width?}→{pngPath,width,height}` (file, not inline JPEG, so agent opens only needed frames — contact-sheet pattern from blender-mcp: grid of sampled frames on request)
- `export_start{range?,format,quality,fps?,includeAudio?,out}→{jobId}`, `export_cancel{jobId}`, `checkpoint_create/restore{label}` (one-click restore, WeftCut lesson)

**Safety (WeftCut + Resolve lessons):**
- Writes default `confirm:true` (client shows diff: `clip-001 6.0→6.5s`); `--write-always` only with explicit flag.
- Session checkpoint at start; every batch = undo steps; `Unlock` belongs to user — agent lock shown in UI ("AI editing… reason: beat-sync").
- Headless cannot raise modals (Resolve headless lesson) — all errors return `{cause,fix,state}`, never hang on dialog.
- Studio-only-style gating does NOT apply — all tools work headless (we test headless==GUI capability like Resolve `-nogui` matrix).

### 2.2 Example MCP run (full messages, trimmed)
You: "Cut pauses, caption, export 9:16."
1. `timeline_get` → `{main:[{id:c1,start:0,dur:720s}], audio:[...]}`.
2. `media_probe c1` → `{duration:720000000, has_audio:true}` + local VAD → pauses `[{12.2s,1.1s},...]`.
3. `checkpoint_create "before-pause-cut"` → `{undo_id:u88}`.
4. For each pause: `element_split{c1,at} + element_delete{pause} ` (ripple). Returns new `rev` each time.
5. Transcribe local → `element_add` 40× `text type subtitle` with `words{ms}`.
6. `preview_render_frame{at:10s}` → `previews/f10.png` → agent opens, sees word overlap → `element_move` words +0.2s.
7. `export_start{format:mp4,quality:high,out:final.mp4}` → polls `export_status` (`12%…100% {output, qc:{duration:46.8s, streams:2, sync:ok, loudness:-14LUFS}}`).
8. User presses Ctrl+Z in desktop → pops `u88` batch — AI work undoes like yours.

```mermaid
sequenceDiagram
  participant You
  participant AI
  participant MCP as cutcut mcp
  participant Core as editor/compositor/export
  You->>AI: cut pauses + captions + 9:16 export
  AI->>MCP: timeline_get
  MCP->>Core: read rev 42
  AI->>MCP: checkpoint_create
  AI->>MCP: split/delete pauses (batch)
  Core->>Core: undo push + save + broadcast
  AI->>MCP: preview_render_frame at 10s
  MCP->>AI: previews/f10.png
  AI->>MCP: export_start
  MCP->>AI: 12%...100% done + qc
```

## 3. CLI — binary, commands, I/O contracts
- Binary: `cutcut`. `clap` derive, `--json` for programs (default human text), exit `0` ok / `2` usage / `3` media-missing / `4` export-failed. `--dir` selects job folder.
- Commands (each = one Action batch):
  - `cutcut new "Name" --shape 9:16 --fps 30` → writes 4 JSON + `assets/` + `.lock` removal. Prints `id`.
  - `cutcut open [--dir .]` → summary `{id, tracks:3, clips:12, duration:46.8s}`.
  - `cutcut import ./a.mp4 [--link]` → copy + probe ticks (stream ticks, NOT container rounded) + thumb + peaks. Prints `mediaId`.
  - `cutcut list --tracks --clips --json` → lanes + segments with `material_id`.
  - `cutcut trim <id> --start 6.5s --end 9.5s` (time parser accepts `s, ms, us, frames@fps, timecode HH:MM:SS:FF`).
  - `cutcut split <id> --at 7s`, `cutcut move <id> --to 12s --track overlay-1`, `cutcut delete <id> [--ripple]`, `cutcut duplicate <id>`.
  - `cutcut effect add --clip <id> --name gaussian-blur --set sigma=8,step=2` (validates against definition params), `effect remove`.
  - `cutcut keyframe set --clip <id> --prop transform.x --at 2s --value 0.5 --curve bezier`, `keyframe list/clear`.
  - `cutcut preview --at 5s --width 540 --out frame.png` (offscreen compositor → PNG, exact tick).
  - `cutcut export --out out.mp4 --format mp4 --quality high --fps 30 --no-audio? --wait --stream` → NDJSON `{"pct":12,"eta_s":40}` … `{"status":"complete","output":".../out.mp4"}`.
  - `cutcut project ensure --name X --fps 30` (idempotent, `dvr apply` lesson), `timeline inspect`, `render submit --preset delivery`, `doctor` (FFmpeg/GPU/fonts/project checks + fix hints), `undo/redo`, `checkpoint`.
- Batch example (nightly):
```bash
cutcut open --dir ./ep01
cutcut split c1 --at 7s
cutcut trim c2 --start 7s --end 10s
cutcut effect add --clip c2 --name gaussian-blur --set sigma=4
cutcut export --out ep01.mp4 --quality high --wait --stream | tee render.log
```

## 4. Under the hood shared path
`CLI parse → Action → editor::dispatch → validate/coerce (params) → quantise time → update target/source + rebase out-anims → prune empties → duration → undo push → atomic save → broadcast`. MCP adds `session + confirm + checkpoint` around the same call. Desktop adds widget refresh around the same call. One test suite covers all three (see 06).
