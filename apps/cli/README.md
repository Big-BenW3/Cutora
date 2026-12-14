# cutora — headless CLI

Same brain as the desktop and the MCP server. Exit codes: `0` ok · `2` usage · `3` media-missing · `4` export-failed.

```bash
cutora new "Ep 01" --shape 9:16 --fps 30
cutora open
cutora import ./clip.mp4 --kind music
cutora list --json
cutora trim <id> --start 6.5s --end 9.5s
cutora split <id> --at 7s
cutora move <id> --to 12s [--track <lane>]
cutora delete <id> [--ripple]
cutora keyframe-set --clip <id> --prop transform.x --at 2s --value 0.5
cutora keyframe-clear --clip <id> --prop volume
cutora track-add --lane text_manual --name Titles
cutora track-add --lane multicam --name CAM
cutora track-set <lane> --muted true
cutora track-remove <lane>
cutora clip-add --track <lane> --at 0s --duration 4s
cutora clip-set-group --clip <id> --group g1
cutora multicam-create --group g1 --name "A-cam"
cutora multicam-add-angle --group g1 --index 0 --material <mediaId> --offset-us 0
cutora multicam-switch --group g1 --angle 1 --at 5s
cutora multicam-set-offset --group g1 --angle 1 --offset-us 250000
cutora multicam-sync --reference <mediaId> --target <mediaId>
cutora transition-add --clip <id> --kind dissolve --duration 0.5s
cutora transition-clear --clip <id>
cutora effect-attach --clip <id> --effect chroma-key
cutora effect-set --clip <id> --effect grade --params '{"exposure": 1.0}'
cutora effect-detach --clip <id> --effect grade
cutora transform --clip <id> --x 0.5 --scale-x 2 --alpha 0.8
cutora speed --clip <id> --speed 1.5
cutora reverse --clip <id> --reverse true
cutora volume --clip <id> --volume 0.8
cutora fade --clip <id> --fade-in-us 250000 --fade-out-us 250000
cutora visible --clip <id> --visible false
cutora text --clip <id> --text "Hello" --size 64 --template pop
cutora text-templates
cutora mask-add --clip <id> --shape circle --feather 0.3
cutora mask-clear --clip <id>
cutora captions-import --track <lane> ./subs.srt
cutora captions-generate --material <mediaId> --track <lane> --model base.en
cutora audio-extract --material <mediaId> --out-name voice.wav
cutora audio-enhance --material <mediaId> --strength 0.6
cutora tts --text "Hello world" --voice en --out-name tts.wav
cutora voice-change --material <mediaId> --pitch-semi 3 --rate 1.0
cutora vocal-isolate --material <mediaId> --mode vocals
cutora media-remove <mediaId>
cutora undo | cutora redo
cutora preview --at 5s --width 540 --out frame.png
cutora export --out ep.mp4 --format mp4 --quality high --wait --stream
cutora draft-import ./draft_content.json   # timeline draft from another editor
cutora doctor
```

Time formats: `6.5s`, `250ms`, `9000us`, `12f@30`, `HH:MM:SS:FF`.
Global flags: `--dir <folder>` (default `.`), `--json` (machine output).

Full reference with flows, NDJSON progress and the error/fix table:
[`website/docs/cli.html`](../../website/docs/cli.html).
