#[cfg(target_os = "linux")]
mod app;

#[cfg(target_os = "linux")]
fn main() {
    app::main();
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("faustian-island-linux: this spike only runs on Linux (X11 or XWayland)");
    std::process::exit(2);
}
