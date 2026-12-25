//! `faustian-s3-chats`: see `s3_chats` (lib.rs) and `spikes/psd1cs/RAPOR.md`.

fn main() {
    let args = match s3_chats::args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("faustian-s3-chats: {e}\n{}", s3_chats::args::USAGE);
            std::process::exit(2);
        }
    };
    std::process::exit(run(args));
}

#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
fn run(args: s3_chats::args::Args) -> i32 {
    s3_chats::app::run(args)
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
fn run(_args: s3_chats::args::Args) -> i32 {
    eprintln!(
        "faustian-s3-chats: this spike has hosts for Linux (WebKitGTK), Windows (WebView2) and macOS (WKWebView) only"
    );
    2
}
