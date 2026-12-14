# CutCut — 04 Screens and User Flows (Full Detail)
> Plain words first, then exact panels, controls, and what code runs per click. Layout mirrors CapCut QML modules so muscle memory transfers; visual tokens are ours.

## 1. Window map (exact)
```
+----------------------------------------------------------------------------------+
| Top bar: [≡ menu] [project name] [undo][redo] [save state] [settings] [Export ▶] |
+----------+------------------------------------------------+======================+
| LEFT     | PREVIEW (Player 56-QML equiv)              | RIGHT              |
| Material |  [canvas 1080x1920 default 9:16]             | FunctionPanel      |
| Panel    |  [▶ ⏸][🔊][fit %][9:16|16:9|1:1][⛶][00:05] | (463-QML equiv)    |
| 300-equiv|  on-canvas handles (move/scale/rotate)      | Inspector          |
| tabs:    |  safe-area guides toggle                    | (selection-driven) |
| Media    |                                              |                    |
| Audio    |----------------------------------------------|                    |
| Text     | TIMELINE (TimeLine 121-QML equiv, full width)|                    |
| Stickers | [magnet][ripple][scissors][trash][copy] [zoom slider]          |
| Effects  | lane headers [V2][MAIN][TXT][AUD][FX] [mute][hide][lock]      |
| Moves    | blocks with thumbs/waves + keyframe dots lane                 |
| Filters  | white line = playhead, time ruler 00:00–00:46                 |
| Fix      | tabs for multiple timelines (MainTimelineTabItem)             |
| search   |                                                              |
+----------+------------------------------------------------+======================+
| Status bar: fps 30 | canvas 1080x1920 | autosaved 12:03 | GPU on | FFmpeg 8.1.3 |
+----------------------------------------------------------------------------------+
```

## 2. Left — MaterialPanel (browser)
Tabs (each a CapCut `MaterialPanel` section):
- **Media:** grid thumbs (from `media::thumbs`), search, sort, import button. Drag thumb → timeline append at playhead OR drop at x→time (`pixelsPerSecond × zoom`). Double-click = append to MAIN. Right-click → reveal in folder, replace, extract audio.
- **Audio:** music, SFX, extracted (`video_original_sound`), recorded, TTS. Each row shows waveform mini (`wave_points`), duration, + button. Drag → audio lane (linked A/V if from same file: moving video moves audio unless unlinked).
- **Text:** Titles, Captions, Templates (local only). Drag → text lane. Each item creates `texts[]` material (flat style + `content` rich JSON kept in sync).
- **Stickers:** static/animated grid (`stickers[]` + `shape_param` + `shape_fill solid|gradient|texture`). Drag → sticker lane, `intrinsicWidth/Height` stored at insert (avoids split-brain geometry — classic lesson).
- **Effects:** scene effects + filters (`video_effects[]`, `effects[]` with `adjust_params,value,intensity_key,time_range`). Drag onto clip (attaches to `extra_material_refs` + own `common_keyframes` + `render_index`) OR to effect lane (clip=null, shared lane allowed).
- **Moves (Transitions):** fade/dissolve list (`transitions{duration,is_overlap}`). Drop BETWEEN two clips: `is_overlap=true` eats both sides, `false` extends. Duration must fit both neighbours — rejected with toast otherwise.
- **Filters:** LUT/preset list (`lumi_hub_path` packages). Click applies to selected (sets `enable_lut` + material ref).
- **Fix (Adjust):** brightness/contrast/saturation/hue/temp + HSL bands + curves + wheels + chroma (`color, intensity, shadow, spill, edge_smooth`) + stabilise (`stable_level,matrix_path`) + denoise/sharpen. Each row = `params/` number/colour definition with slider + diamond keyframe toggle.

All inserts go through `Actions.invokeAction` (never direct `editor.*`), so undo/keybindings/toasts work. This mirrors classic `invokeAction` rule.

## 3. Middle — Preview (Player)
- Canvas: `wgpu` surface, `Bgra8Unorm`, top-left origin after `copy_external_image_to_texture`. Fit % changes VIEW only. Shape switch triggers `responsive_layout` relayout (target_follow/size_layout).
- Transport: play/pause (Space/JKL), frame step (,/.), mute preview (does NOT mute export), time `MM:SS:FF`, fps indicator, GPU/HW badge.
- On-canvas: drag = `transform.x/y`, corners = `scale` (Shift = uniform via `uniform_scale.on`), rotate handle = `rotation`, guides = safe areas for 9:16/1:1.
- Playhead binding: `playback.bindTimelineScope()` — clock in `MediaTime`, audio mixer synced, waveforms follow.

## 4. Right — FunctionPanel (Inspector, selection-driven)
Empty state: "Click a clip to edit its settings." When selected, sections built FROM `params/` definitions (not hard-coded):
- **Video:** scale X/Y (linked if `uniform_scale.on`), transform X/Y NDC, rotation°, flip H/V, alpha 0…1, speed (0.25–4 + curve button), reverse tick, stabilise level, HDR nits.
- **Audio:** volume (allows >1, e.g. 1.81 seen), fades `fade_in/out_duration`, balance/pan, pitch-keep, loudness target.
- **Text:** font dropdown (`system_font_list` + bundled), size, colour + alpha, letter/line spacing, border (colour/width/mode), background (colour/alpha/width/height/offset/round/stroke/style), shadow (colour/alpha/angle/distance/point/smoothing), alignment, line_max_width, path typesetting (curve, offset_on_path, loop).
- **Effect:** sliders generated from `EffectDefinition.params` (e.g. `sigma, step, intensity`), each with keyframe diamond if `keyframable`.
- **Mask:** shape dropdown (circle/rectangle/linear/mirror/heart/star), centreX/Y, width/height (canvas-width-normalised: full 9:16 = 1.0×1.777), rotation, roundCorner, feather, expansion, invert, stroke (colour/width), shadow (colour/alpha/angle/distance). Keyframes target `constant_material_id`.
- **Speed/Curve:** constant rate vs `curve_speed{speed_points[]}` editor.
Every number/colour field: `useKeyframed*Property` behaviour — diamond toggles keyframe at playhead, typing writes static unless keyframed (then writes channel), `onReset→commitValue`, scrub drag supported.

## 5. Bottom — Timeline (the workbench)
- Ruler: time in `MM:SS`, zoom slider = `pixelsPerSecond` (view only). `ruler-utils`, `zoom-utils`, `scale.ts` port.
- Lanes: headers with name + mute (attribute 1 mirrors to `track_attribute` + `config.video_mute` for main) + hide (`visible=false`) + lock. Drag header to reorder (changes `track_render_index` → draw order since `render_index_track_mode_on:true`).
- Clips: blocks with thumb strip / waveform, name, duration, badges (proxy, linked, keyframed diamond, effect dot). Selected = blue border.
- Tools: Split (scissors, `S` or Ctrl+B — splits selected at playhead: `target+source` divided, out-animations rebased), Trim (drag edge: head advances `source.start`, tail shortens durations, speed-kept consistent), Move (drag middle: changes `target.start`), Delete (trash, ripple closes gap if enabled via `closegap/`), Duplicate (Ctrl+D copies material ref + new IDs), Linkage (magnet link settings `pc_maintrack_linkage_panel`), Range select (drag empty area), Replacement (drop new file on existing clip keeps effects), Speed control (segment/speedcontrol: constant vs curve), Keyframe lane (dots at `time_offset`, drag to retime, right-click easing Line/Bezier + `graphID` shared curve), `track/header` menus, `ai_timeline_generator` (local beat/pause detect → cut list for approval, never auto-applied).
- Tabs: multiple timelines (`MainTimelineTabItem`), compound clip double-click opens nested draft (same folder shape).
- Playhead: white line + time, I/O set in/out (`export_range`), snap list (`auto_adsorb`, element edges, beats, markers, playhead).

## 6. Export dialog (41-QML equiv)
Fields: format MP4/WebM (`EXPORT_FORMAT_VALUES`), quality Low/Medium/High/VeryHigh (bitrate ladder), fps dropdown (24/25/30/50/60), include-audio tick, width×height (from `canvas_config`, custom allowed), file name + folder, estimated size, Export + Cancel. Progress bar + `% + fps + eta`, log tail on failure (`cause + fix`, never silent). No VipBiz paywall view. Output verified: non-empty, streams present, A/V sync check, duration ±1 frame.

## 7. Four flows click-by-click (with under-the-hood call)
**A. First vertical video:** New (shape 9:16 → `canvas_config{1080,1920,"9:16"}`) → Import (`media_import` copies to `assets/video/`, probes ticks, writes `videos` + `thumbs/waves`) → drag to MAIN (`element_add target=0 source=full`) → trim edges (`element_trim` updates both timeranges) → split at 7s (`element_split` divides + rebases out-anim) → Text drag → type (`texts` flat+content sync) → music drag → volume 0.3 + fade 1s (`audio_fades`) → Play (`scene_builder at T`) → Export High MP4 (`export_start` offscreen → FFmpeg).

**B. Blur + grow keyframe:** click clip → Effects blur → diamond ON size 1.0 at T0 → move +2s size 1.5 → dots appear. Preview: `resolveNumberAtTime` per frame + `buildPasses` adds H+V iterations. Export bakes same.

**C. Captions local:** select clip → Captions Recognise → whisper local → `texts[] type subtitle` + `words{ms-relative}` → fix spelling (writes both flat + content) → restyle lane header (bulk `commitValue`).

**D. Fix mistake:** Ctrl+Z pops `CommandManager` (works for click/CLI/MCP). Autosave: debounce 2s → temp + rename + `.bak`. Kill mid-write → next open loads last good.

```mermaid
flowchart TD
  U[pointer/keyboard] --> AC[invokeAction]
  AC --> CM[CommandManager + undo]
  CM --> ED[editor ops: trim/split/move]
  ED --> SV[atomic save]
  ED --> TL[timeline lane redraw]
  ED --> PV[preview scene at playhead]
```
