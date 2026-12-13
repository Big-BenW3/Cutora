# cutora — headless CLI

Same brain as the desktop and the MCP server. Exit codes: `0` ok · `2` usage · `3` media-missing · `4` export-failed.

```bash
cutora new "Ep 01" --shape 9:16 --fps 30
cutora open
cutora import ./clip.mp4
cutora list --json
cutora trim <id> --start 6.5s --end 9.5s
cutora split <id> --at 7s
cutora move <id> --to 12s [--track <lane>]
cutora delete <id> [--ripple]
cutora keyframe set --clip <id> --prop transform.x --at 2s --value 0.5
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
