# CutCut — 02 Data Architecture and Schema (Full Detail)
> Plain-words first, then every field, every file, every time rule. Sources: 38 real CapCut 9.0.0.3858 `draft_content.json` files (19–588 KB, 414 segments, 144 tracks) + `videoeditor.dll` 31,602 demangled symbols (`lvve::Material*`, `lvve::Segment*`, `lvve::Keyframe*` accessor names = JSON keys). Empty-in-samples categories are marked SYMBOL-ONLY (keys real, no example values invented).

## 1. One-paragraph plain version
A job is a folder. Four text files describe everything (lanes, clips, store room, saved changes). A subfolder holds copies of your videos/music/pictures. Helper folders hold small preview pictures the app can remake. If you copy the folder, you copied the job. No internet. No database server.

```
my-job.opencut/
  project.json        # 1 line identity: id, name, canvas W×H+ratio, fps, total length µs
  tracks.json         # lanes in draw order + clips in time order
  materials.json      # store room: 50+ named lists, every asset/effect/mask/speed/fade
  keyframes.json      # saved changes over time per clip per property
  assets/video/ audio/ image/   # LOCAL copies (relative paths only, never C:\ absolute)
  proxies/ thumbs/ waves/       # derived: small edit copies, thumbnails, waveform peaks
  .lock               # 0 bytes while open
  .bak/               # previous good save
```

CapCut original layout for comparison (we import from it, we do not write it):
`%LOCALAPPDATA%\CapCut\User Data\Projects\com.lveditor.draft\<name>\draft_content.json` (THE timeline, several hundred KB) + `.bak` + `draft_meta_info.json` (media bin + cloud metadata) + `draft_virtual_store.json` (bin folder tree type1 child/parent pairs) + `draft_settings` INI (`draft_create_time`, `draft_last_edit_time`, `real_edit_seconds`) + `draft_cover.jpg` + `timeline_layout.json` + `draft_agency/biz_config.json` + `attachment_editing.json` (feature-use ledger `is_use_chroma_key`, `is_use_curve_speed`…) + `key_value.json` (analytics per material) + `root_meta_info.json` index + `Timelines\project.json` (`{id, main_timeline_id, timelines[{id,name,create_time,is_marked_delete}], version}`) + `Timelines\<uuid>\draft_content.json` (byte-identical copy of active timeline, verified by MD5) + `subdraft\<uuid>\` (compound clips, each a full draft) + `Resources\` (audioAlg/videoAlg/digitalHuman byproducts) + `matting\ adjust_mask\ smart_crop\ qr_upload\` (algorithm caches) + `template.tmp`.

## 2. Time system — down to the integer
- Unit: integer microseconds (µs). 1s = 1,000,000. 30fps frame = 33333/33334 alternating (`round(frames*1e6/fps)`). 185-frame clip = 6166666 (CapCut truncates, not rounds — we copy truncate to match import).
- Sped-up clip: `target.duration ≈ source.duration / speed`, stored independently, writer keeps consistent. 11.3667s at 1.5x → written 7.5778s → CapCut rounds UP to whole frame 7.6s (228 frames), later clips shift (magnetic main). Our writer replicates round-up.
- Still image: `10800000000` µs = 3 hours = "unbounded until trimmed".
- `time_offset` in keyframes = µs FROM SEGMENT START, not timeline. Frame-quantised.
- Subtitle `words.start_time/end_time` = MILLISECONDS relative to segment — the ONLY ms field. Everything else µs.
- Outside timeline: `draft_settings` seconds, `draft_meta_info.import_time` seconds next to `import_time_ms` microseconds, `tm_draft_*` microseconds. Never assume.

## 3. Top-level project fields (our `project.json` + CapCut `draft_content` top for import)
CapCut 35 keys (36 with `mixed_track_mode_on`): `id` UUID (= Timelines dir name), `version` 360000 always, `new_version` "161.0.0"…"177.0.0" (real schema mover), `draft_type` "video", `source` "default", `name/path` empty (real name in meta), `duration` µs total, `fps` float (30.0), `is_drop_frame_timecode`, `canvas_config{width,height,ratio ("original"/"9:16"/etc), background null}`, `color_space` 0, `config` (25–26 keys: `video_mute, use_float_render, material_save_mode, export_range{in,out,cancel,by_segment}, adjust_max_index, combination_max_index, sticker_max_index, original_sound_last_index, extract_audio_last_index, record_audio_last_index, subtitle_recognition_id, subtitle_taskinfo, lyrics_recognition_id, lyrics_sync, subtitle_sync, voice_change_sync, sticker_max_index, multi_language_mode/main/current/list, subtitle_keywords_config, maintrack_adsorb (magnet snap true), system_font_list, zoom_info_params`), `materials`, `tracks`, `keyframes{8 buckets}`, `keyframe_graph_list` (named easing curves by graphID), `relationships` (empty), `platform/last_modified_platform{app_id 359289, app_source cc/lv, app_version (creation version, NOT reliably updated — 8.2.0 seen in 9.0 files), device_id/hard_disk_id/mac_address hashed, os, os_version}`, `create_time/update_time` 0 (real in meta), `cover/retouch_cover/static_cover_image_path`, `extra_info`, `group_container/mutable_config` null, `free_render_index_mode_on` false, `render_index_track_mode_on` true (track order authoritative), `mixed_track_mode_on` (9.0 only), `lyrics_effects`, `time_marks{id, mark_items[{id,title,color,time_range{start,duration}}]}` e.g. Marker 01 #00c1cd at 2900000, `smart_ads_info{draft_url,page_from,routine}`, `uneven_animation_template_info`, `function_assistant_info` 37 toggles (auto_caption, enhance_quality, normalize_loudness + segment lists).

Our file splits this into 4 files but keeps every semantic: `project.json` (id,name,canvas,fps,duration,color_space,config), `tracks.json`, `materials.json`, `keyframes.json`.

## 4. Tracks — 7 fields, no more
`{id, type, attribute, flag, name, is_default_name, segments[]}`. Segments stored in time order, must not overlap in same lane (main also must abut end-to-end; gaps auto-closed if ripple on).

| type | flag observed | attribute | notes |
|---|---|---|---|
| video main | 0, exactly 1× per draft, always `tracks[0]` | 0 | magnetic (`maintrack_adsorb`), muted copy has `attribute 1` + `config.video_mute` |
| video overlay | 2 (50× in 38 drafts) | 0 | picture-in-picture |
| text manual | 0 (20×) | 0 | user titles |
| text auto | 1 (4×) | 0 | auto-caption lane |
| audio | 0 always (28×, 2 with attribute 1) | 0/1 | `track_attribute:1` mirrors on segments when muted/locked lane |
| sticker | 0 | 0 | animated stickers |
| effect/filter/adjust | — | — | SYMBOL-ONLY in samples; effect segments have `clip:null`, share one lane per effect type allowed |

## 5. Segments — 51 keys, 4 that matter most
All lanes share one shape (even audio carries `clip:null`, text carries `volume`).

| Field | Meaning + rules |
|---|---|
| `id` | segment UUID. |
| `material_id` | PRIMARY material. Category implied by lane: video lane→`videos` (or `drafts` for compound), text→`texts`, audio→`audios`, sticker→`stickers`. |
| `extra_material_refs[]` | FLAT unordered UUIDs of companions. Loader looks each up in pool, dispatches by found category to typed slots (see §7). No type tag = schema never changes when new effect added. Cost: must build full index before interpreting any segment; bad ID silently drops effect (validate on load, report). |
| `target_timerange{start,duration}` | µs ON TIMELINE. Move = change start. |
| `source_timerange{start,duration}` | µs INSIDE SOURCE. Trim head = advance start, target.start stays. `null` for text/sticker. Example audio: target `{6600000,866666}` source `{0,866666}`. |
| `render_timerange{0,0}` | reserved pre-render cache, always zero in samples. |
| `speed` | duplicate of `speeds` material for fast read. |
| `render_index`, `track_render_index` | draw order. `track_render_index` = index in `tracks[]`, always consistent. `render_index`: main 0, overlay small ints non-unique/non-monotonic (14,7,2 seen in one lane), text/sticker base 14000 incrementing per caption run. With `render_index_track_mode_on:true`, track order wins; `render_index` legacy + free-mode key. WE keep explicit per-segment index, single mode. |
| `clip{scale{x,y},transform{x,y},rotation,flip{h,v},alpha}` or `null` | transform. `transform` NDC −1…+1 centre-origin +y UP (proof: 1080×1920 captions at y −0.56 → 538px below middle = 1498px top = lower third; full-height divisor would put it off-frame 2035px). Observed x −0.586…+0.554, y −0.749…+0.872. `scale` canvas-fit-relative (contain, not cover: 250/330/1024 photos share 0.2536; 960×146 banner 0.527 = 1011×154 contain vs 3741×569 cover). Text scale relative to layout box. `rotation` deg clockwise about centre. `alpha` 0…1. `flip` before rotation. `uniform_scale{on,value}` = UI lock flag only; renderer reads `scale.x/y`. |
| `volume,last_nonzero_volume` | linear gain, >1 seen (1.81). |
| `visible` | per-clip video mute. |
| `reverse,is_loop,is_tone_modify(pitch-keep),intensifies_audio,cartoon` | select pre-baked derivatives on `videos` material (`reverse_path`, `intensifies_path`, `cartoon_path`). |
| `enable_*` 14 flags | per-stage bypass (`lut,adjust,hsl,color_curves,hsl_curves,color_wheels,video_mask,mask_stroke,mask_shadow,smart_color_adjust,color_match_adjust,color_correct_adjust,adjust_mask,color_adjust_pro`). Materials stay, stages toggle. |
| `hdr_settings{mode,intensity,nits=1000}` | HDR. |
| `group_id` | non-empty when grouped in UI. |
| `common_keyframes[]`, `keyframe_refs[]` | new generic list vs old bucket IDs (empty in samples). |
| `responsive_layout{enable,target_follow,size_layout,horizontal_pos_layout,vertical_pos_layout}` | auto-relayout on canvas ratio change. |
| `source` | provenance (`segmentsourcenormal` + `image,aivoice,smarteditaudio/text/quickclip,qualitycompare,imageeditorsticker,intelligentfunctionrecommendautocaption/captionopt`). |
| bookkeeping | `state,template_id,template_scene,raw_segment_id,is_placeholder,template_id,caption_info,lyric_keyframes{null},segment_color_tag,desc,digital_human_template_group_id,color_correct_alg_result,uniform_scale,track_attribute,is_placeholder,freeze,corner_pin,surface_trackings,object_locked,smart_motion,multi_camera_info,enable_mask_stroke/shadow/color_adjust_pro/color_match_adjust/color_correct_adjust/adjust_mask,raw_segment_id`. |

## 6. Materials pool — ~54 lists, download-block pattern
Always emitted (empty arrays when unused). Full 9.0 list: `ai_text_effects(only newest) + ai_translates, audio_balances, audio_effects, audio_fades, audio_pannings, audio_pitch_shifts, audio_track_indexes, audios, beats, canvases, chromas, color_curves, common_mask, digital_human(_model_dressing), drafts, effects, flowers, green_screens, handwrites, hsl, hsl_curves, images, log_color_wheels, loudnesses, manual_beautys, manual_deformations, material_animations, material_colors, multi_language_refs, placeholder_infos, placeholders, plugin_effects, primary_color_wheels, realtime_denoises, shapes, smart_crops, smart_relights, sound_channel_mappings, speeds, stickers, tail_leaders, text_templates, texts, time_marks, transitions, video_effects, video_radius, video_shadows, video_strokes, video_trackings, videos, vocal_beautifys, vocal_separations`.

Downloadable-resource block (every CDN effect): `resource_id/stable catalogue id, third_resource_id, effect_id, path (ABSOLUTE local cache …\Cache\effect\<id>\<md5> — NOT portable, we store catalogue id + derive path), name (localised e.g. Kreis, Wort für Wort), category_id/name, panel, platform all, source_platform 0 built-in/1 downloaded, request_id (API fetch), material_resource_id/material_source_platform`.

Per-category essentials:
- `videos` (~100 fields): `type video/photo/gif, id, path, material_name, duration (10800000000 still), width/height, has_audio, crop{8 corners 0…1 quad + crop_ratio free/locked + crop_scale} (NOTE: CapCut puts crop on MATERIAL — duplicates entry per crop variant, 70 videos for 45 segments seen; WE put crop on segment), matting{flag,path,strokes,expansion,feather,reverse,mask_video_path}, stable{stable_level,matrix_path,time_range}, video_algorithm{algorithms[],super_resolution,noise_reduction,deflicker,quality_enhance,motion_blur_config,complement_frame_config,ai_in_painting,ai_background_configs,mouth_shape_driver,ai_expression_driven,ai_motion_driven,aigc_generate_list,path}, reverse/intensifies/cartoon/intensifies_audio paths (baked derivatives), video_mask_stroke/shadow, beauty presets, corner_pin/surface_trackings/object_locked/smart_motion/multi_camera/freeze null when unused, check_flag bitfield (62978047 seen), aigc_type/is_ai_generate_content/history/copyright`.
- `audios`: `type video_original_sound/music/record/tts/sound, path, duration, name, local_material_id, music_id/resource_id, wave_points[], copyright_limit_type`, huge TTS block (`tone_speaker, tone_emotion_*, tts_task_id, is_ai_clone_tone, moyin_emotion, tts_benefit_info`) inert for normal audio.
- `texts`: flat style (`text_color #rrggbb, text_alpha, font_size, font_path, alignment, letter_spacing, line_spacing, border_color/width/alpha/mode, background_* 11 fields incl round_radius/vertical_offset, single_char_bg_*, shadow_* (point x/y + angle/distance), bold_width, italic_degree, underline/width/offset`) + `content` JSON STRING rich model (`text, styles[{fill{render_type solid, solid{color:[float×3 0…1]}}, font{path,id}, strokes[{color,width,mode}], size, useLetterColor, range[start,end)}]`, `base_content` pre-style) — flat + content must be kept in sync by writer. Layout `line_max_width 0…1, typesetting 0h/1v, line_feed, fixed_width/height (−1 auto), autoAdaptCanvasEnabled, inner_padding`, path typesetting `text_curve, enable_path_typesetting, text_typesetting_paths, offset_on_path, text_loop_on_path`. Captions: `type subtitle, words{text[],start_time[],end_time[]}` MILLISECONDS segment-relative, `group_id (de-DE-…), language, recognize_task_id`.
- `stickers`: resource block + `shape_param{shape_type,roundness[],custom_points[]}, shape_fill_render_style{render_type solid|gradient|texture}, radius per-corner, border, shadow, cycle_setting`.
- `canvases/material_colors`: EVERY visual segment carries both. `canvases{type canvas_color/blur/image/blend, color, blur, image, album_image, image_id}`, `material_colors{solid_color,is_color_clip,is_gradient,gradient_colors[],percents[],angle}`.
- `speeds{type speed,mode 0 const/non-zero curve,speed,curve_speed{name,source_platform,speed_points[]}}`.
- `material_animations{type sticker_animation/video_animation, animations[{id,type in/out/group/caption,start µs segment-relative,duration,resource block,category_id/name,material_type,platform,source_platform,anim_adjust_params,request_id}], multi_language_current}` — one slot per segment holding ordered list (out starts at segDur−animDur, rebase on trim).
- `common_mask{type mask,category video,name,resource_type circle/rectangle/linear/mirror/heart/star,resource_id,path,constant_material_id STABLE (keyframes point HERE not id),is_old_version,contour_path,track_segment,config{centerX,centerY NDC, width,height NORMALISED TO CANVAS WIDTH (full 9:16 rect = 1.0×1.7857 — width/1080, NOT height),aspectRatio,rotation,roundCorner 0…1,feather 0…1,expansion,invert},text_config}` + SYMBOL-ONLY `contour_path` freehand.
- Colour: `hsl{type,version,hsl_color_type,custom_color #FFE64444,hue,sat,light,interacting,constant_material_id,path,lumi_hub_path}` ×6 per graded clip (one per band, lumi = render-graph subdir = grading is a downloaded package); `primary/log_color_wheels{lift,gamma,gain,offset,intensity,visible,panel,path,lumi_hub_path,resource_id}`; `color_curves{luma,red,green,blue (ColorCurvesPoint[]),link_status,select_channel,visible,panel,path,lumi_hub_path}`; `video_shadows{enable,color,alpha,angle,distance,ambiguity,path…}`; `video_strokes{enable,color,adjust_params,path…}`; `effects{adjust_params,value,intensity_key,time_range,visible,panel_id,category_key,sub_category_*,exclusion_group,lumi_hub_path,color_match_info,smart_color_mode,face_adjust_params,bloom_params,beauty_face_auto_preset_id,enable_skin_tone_correction,report_name,formula_id,version}`.
- Audio-adjacent: `audio_fades{fade_in/out_duration µs,fade_type}`, `loudnesses{enable,target_loudness,file_id,loudness_param,time_range}`, `sound_channel_mappings{audio_channel_mapping,is_config_open,type}`, `vocal_separations{choice,removed_sounds[],production_path (stem file),final_algorithm,time_range}`, `beats{ai_beats{beats_path .beat in Cache\music\,beats_url,melody_percents[]},user_beats[],gear,mode}`.
- Housekeeping emitted per segment whether used (292 each for 292 segments seen — trades size for uniform shape; WE emit only when used + default on read): `speeds, placeholder_infos{meta_type,res_path,res_text,error_path,error_text}, sound_channel_mappings, vocal_separations`.
- SYMBOL-ONLY (DLL accessor names, no samples): `transitions{duration,is_overlap (eat both clips vs extend),is_ai_transition,video_path,task_id + resource block, stored on LEFT segment}`; `video_effects{adjust_params,value,time_range,apply_time_range,render_index,track_render_index,item_effect_type,sub_type,bind_segment_id,common_keyframes (effect params animate independently),effect_mask,enable_mask*,disable_effect_faces,transparent_params,covering_relation_change,formula_id,version,algorithm_artifact_path}+resource`; `chromas{color,intensity/shadow/spill/edge_smooth,should_transfer_color,version,path,resource_id}`; `text_templates{resources,text_info_resources,non_text_info_resources,material_text_ranges,merge_content,render_mode,is_3d/is_dynamic_build/is_pre_rendered/is_uneven_animation/is_lyric_effect,lyric_group_id,preview_time,command,resource_type,preset_resource_id,current/origin_word_info,ai_emoji*,aigc_*,check_flag,text_to_audio_ids}`; `shapes/flowers/manual_*` retouch; `smart_crops/green_screens/handwrites/images/digital_humans` (same resource pattern).

## 7. Extra-refs slot table (loader logic)
Loader: build `id→(category,object)` index → for each segment UUID in `extra_material_refs`, match category → assign slot. `SegmentVideo` slots (from `lvve::SegmentVideo` accessors): `material,speed,canvas,background,material_color,sound_channel_mapping,vocal_separation,placeholder_info,transition,filter,chroma,video_mask,video_effects[](plural, ordered by render_index),plugin_effects[](plural),animations,anim,audio_fade,audio_panning,audio_pitch_shift,audio_track_index,beat,loudness,adjust,beauty,reshape,makeup_root,manual_beautys,manual_deformation,realtime_denoise,green_screen,smart_crop,smart_relight,digital_human(+model_dressing),video_tracking,surface_trackings,matting,ai_matting,ai_translate,crop,stable,stretch_leg,radius,shadow,stroke,video_mask_shadow/stroke,corner_pin,figures,material_draft,vocal_beautify,voice_change,multi_camera_info`. `SegmentText`: `material,effect,effects,flowers,shape,bloom,animations,caption_info,video_tracking,multi_language_material_refs`. `SegmentAudio`: `material,fade,beat,speed,loudness,balance,audio_panning,audio_pitch_shift,vocal_separation,realtime_denoise,voice_change,ai_translate`.

## 8. Keyframes — both mechanisms
Current `common_keyframes[]` per segment: `{id,property_type,material_id ("" = segment prop like Position/Scale, else constant_material_id for mask/material prop),keyframe_list[{id,time_offset µs segment-relative,values[number[]] (scalar 1-elem, colour/point vector),string_value,curveType Line observed,graphID,left_control{x,y},right_control{x,y}}]}`. Current material value == last keyframe value (writer invariant). 184 `property_type` strings grouped: Geometry (PositionX/Y,ScaleX/Y,Scale,Rotation,Alpha,GlobalAlpha,Zoom,CornerPin×4,SmartMotion,ObjectLocked), Audio (Volume,LastVolume,Fade,AudioPanning), Basic colour (Brightness,Contrast,Saturation,NaturalSaturation,Hue,Temperature,Tone,HightLight sic,Shadow,White,Black,Sharpen,Clear,Vignetting,Particle,LightSensatione sic,LUT,LUTSkin,Filter), Advanced (ColorCorrect/Dehaze/Level/Match/Soften/RestoreDetail/BacklightCorrection/SmartColorAdjust/SkinToneCorrection,Primary/LogWheelIntensity,HslH/S/LIntensity), Chroma (Intensity,Shadow,Spill,EdgeSmooth), Masks legacy `KFTypeMask*` (PostionX/Y sic,SizeX/Y,Rotation,Feather,RoundCorner,Stroke×7,Shadow×5) + current `KFTypeCommonMask*` (PositionX/Y,SizeWidth/Height,Rotation,Feather,Expansion,RoundCorner,Scale) + `AdjustColorMask*` + `ContourPath`, Text/shapes (TextColor/Alpha/GradientColor/Angle/Alpha/Percent/CurveAngle/InstanceOpacity,BorderColor/Width/Alpha/Mode,BackgroundColor/Alpha/Width/Height/OffsetX/Y/RoundRadius/Stroke/Style,ShadowColor/Alpha/Angle/Distance/Point/Smoothing,Bloom×6,Shape×30), Retouch (Slim,Stretch), Decoration (VideoRoundness,VideoShadow×5), Light (LightSource Color/Intensity/Radius/PostionX/Y sic/DistanceZ/SpecularIntensity), Effect params (`EffectAdjustParam1/2/3` only — downloaded sliders keyframe through 3 generic slots; WE address params by name instead), Sentinels (None,Graph,VoH). Engine `VKFF*` C symbols = enum→string table (`VKFFPosition…VKFFEnd`).

Legacy `keyframes{8 buckets}+keyframe_refs[]`: `lvve::KeyframeVideo` fixed struct (position,scale,rotation,alpha,volume,last_volume,fade,graph,brightness…filter,color_correct…skin_tone…,primary/log_intensity,chroma_*,mask_config,figure_*,effect_adjust_param_1/2/3). Empty in all 38 samples. Importer handles both, writer emits `common_keyframes` only.

```mermaid
flowchart TB
  A[assets files] --> B[materials pool by id]
  B --> C[segments material_id + extra_refs]
  C --> D[target/source ranges]
  D --> E[keyframes at local time]
  E --> F[compositor draw]
```
