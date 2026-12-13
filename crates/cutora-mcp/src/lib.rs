//! Cutora MCP server core (headless).
//!
//! Speaks JSON-RPC 2.0 over stdio with LSP-style `Content-Length` framing,
//! the same transport every MCP client (Claude, Codex, Cursor) already
//! speaks. One session = one job folder + one [`crate::session::McpSession`].
//!
//! Writes that mutate the project are confirm-gated by default (the client
//! gets a `confirm_token` + human summary and re-calls with the token).
//! Every write returns an `undo_id` and every batch can roll back to the
//! session checkpoint — the desktop Ctrl+Z pops the same stack.

pub mod protocol;
pub mod server;
pub mod session;
pub mod tools;

pub use protocol::{McpError, MCP_VERSION};
pub use server::run_stdio;
pub use session::McpSession;
pub use tools::{all_tools, is_write_tool, ToolDef};
