//! Cutora desktop binary.
//!
//! Default build is headless (prints how to launch the window). The real
//! GPUI window lives behind `--features gui` (`shell_gui`).

fn main() {
    #[cfg(feature = "gui")]
    {
        cutora_desktop::shell_gui::run();
    }

    #[cfg(not(feature = "gui"))]
    {
        println!("cutcut-desktop: build with --features gui to launch the GPUI window");
    }
}
