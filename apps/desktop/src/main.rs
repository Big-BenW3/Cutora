//! Cutora desktop binary.
//!
//! Default build is headless (prints how to launch the window). The real
//! GPUI window lives behind `--features gui` (`shell_gui`).
//!
//! Usage: `cutcut-desktop [--dir <job>]` (defaults to the current folder).

fn main() {
    #[cfg(feature = "gui")]
    {
        let dir = std::env::args()
            .skip(1)
            .find_map(|a| {
                let mut parts = a.splitn(2, '=');
                match (parts.next(), parts.next()) {
                    (Some("--dir"), Some(d)) => Some(std::path::PathBuf::from(d)),
                    _ => None,
                }
            })
            .or_else(|| {
                let mut args = std::env::args().skip(1);
                let mut out = None;
                while let Some(a) = args.next() {
                    if a == "--dir" {
                        out = args.next().map(std::path::PathBuf::from);
                        break;
                    } else if !a.starts_with('-') && out.is_none() {
                        out = Some(std::path::PathBuf::from(a));
                    }
                }
                out
            })
            .unwrap_or_else(|| {
                std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
            });
        cutora_desktop::shell_gui::run_in(&dir);
    }

    #[cfg(not(feature = "gui"))]
    {
        println!("cutcut-desktop: build with --features gui to launch the GPUI window");
    }
}
