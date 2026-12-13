# cutcut-mcp — MCP server (stdio JSON-RPC)

One process = one job folder = one headless session. Point any MCP client (Claude, Codex, Cursor) at it:

```json
{ "mcpServers": { "cutora": { "command": "cutcut-mcp", "args": ["--dir", "./ep01"] } } }
```

- Transport: JSON-RPC 2.0 over stdio, LSP-style `Content-Length` framing.
- Resources: `opencut://project`, `opencut://project/scenes/{id}`, `opencut://media/{id}` (+ `prompts/list|get`: summarize, suggest cuts, caption fix).
- Read tools (always on): `timeline_get`, `element_get`, `playhead_get/set`, `media_list`, `effect_list`, `keyframe_list`, `preview_render_frame` (file path, not inline), `export_status`, `doctor`, `checkpoint_create`.
- Write tools (confirm-gated, undoable, return `undo_id`): `element_add/delete/trim/split/move`, `track_add/remove/set` (main lane protected), `effect_apply/set/remove` (params validated + clamped), `element_set_transform/speed/reverse/volume/fade/visible/text`, `mask_add/clear`, `captions_import`, `keyframe_set/clear`, `media_import/remove`, `export_start/cancel`, `checkpoint_restore`, `undo/redo`.

Confirm flow: first call returns error `4001` with `{confirm_token, summary}` (nothing mutated); re-call with the token executes the stored args — bait-and-switch is rejected. Sessions start from a checkpoint; `checkpoint_restore` or desktop Ctrl+Z rolls everything back.

Flags: `--dir` (default `.`), `--write-always` (skip per-call confirmation). `--http` is recognised but not yet implemented (stdio is the V1 transport).

Full reference with the confirm sequence and an end-to-end agent run: [`website/docs/mcp.html`](../../website/docs/mcp.html).
