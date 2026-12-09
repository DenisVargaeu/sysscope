mod app;
mod models;
mod monitor;
mod resources;
mod system;
mod ui;
mod window;

fn main() -> gtk4::glib::ExitCode {
    app::run()
}
