#[cfg(all(target_os = "linux", has_wpe))]
mod app;

#[cfg(all(target_os = "linux", has_wpe))]
fn main() {
    app::main();
}

#[cfg(not(all(target_os = "linux", has_wpe)))]
fn main() {
    eprintln!("faustian-wpe-probe: built without WPE WebKit (Linux with wpe-webkit-2.0 only)");
    std::process::exit(3);
}
