mod app;
mod models;
mod monitor;
mod resources;
mod system;
mod tui;
mod ui;
mod version;
mod window;

use gtk4::glib;

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return glib::ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("SysScope {}", version::detailed());
        return glib::ExitCode::SUCCESS;
    }

    if args.iter().any(|a| a == "-t" || a == "--tui") {
        return match tui::run() {
            Ok(()) => glib::ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("sysscope: failed to launch TUI: {err}");
                glib::ExitCode::FAILURE
            }
        };
    }

    app::run()
}

fn print_help() {
    println!(
        "SysScope {} — Native Linux System Monitor (GTK4 GUI + Ratatui TUI)

USAGE:
    sysscope [OPTIONS]

OPTIONS:
    -t, --tui       Launch in terminal UI (TUI) mode (works headless / over SSH)
    -h, --help      Print help information
    -V, --version   Print version and build metadata",
        version::detailed()
    );
}
