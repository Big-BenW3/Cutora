//! cutcut-mcp: MCP server binary (stdio JSON-RPC).
//!
//! One process = one job folder = one headless session. Desktop watches the
//! same folder, so AI edits appear live and undo with one click.
//!
//! Exit codes: 0 ok (clean EOF), 2 usage, 4 job open failed.

use clap::Parser;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "cutcut-mcp", version)]
struct Cli {
    /// Job folder.
    #[arg(long, default_value = ".")]
    dir: PathBuf,
    /// Allow writes without per-call confirmation (client takes responsibility).
    #[arg(long, default_value_t = false)]
    write_always: bool,
    /// Streamable HTTP transport (not yet implemented — use stdio).
    #[arg(long, default_value_t = false)]
    http: bool,
    /// HTTP port (with --http).
    #[arg(long, default_value_t = 8931)]
    port: u16,
}

fn main() {
    let code = run();
    std::process::exit(code);
}

fn run() -> i32 {
    let cli = Cli::try_parse();
    let cli = match cli {
        Ok(c) => c,
        Err(e) => {
            e.print().ok();
            return 2;
        }
    };
    if cli.http {
        eprintln!("error: --http transport is not implemented yet (fix: use stdio — pipe JSON-RPC over stdin/stdout)");
        return 2;
    }
    cutora_mcp::run_stdio(cli.dir, !cli.write_always);
    0
}
