//! `faustian-app`: the Faustian window (Ü0). `--hidden` never shows it; `--smoke` is hidden
//! and quits when the shell page is ready (exit 0) or at the exit timer (exit 1). One JSON
//! event per line on stdout.

#[cfg(target_os = "macos")]
mod mac;

fn main() {
    let args = match faustian_app::parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("faustian-app: {e}");
            eprintln!("{}", faustian_app::USAGE);
            std::process::exit(2);
        }
    };
    #[cfg(target_os = "macos")]
    std::process::exit(mac::run(args));
    #[cfg(not(target_os = "macos"))]
    {
        let _ = args;
        // The Linux (WebKitGTK) and Windows (WebView2) island hosts come from S3's.
        println!(
            "{}",
            faustian_app::event_line(
                "unsupported",
                serde_json::json!({"msg": "the island host is macOS-only so far"})
            )
        );
        std::process::exit(3);
    }
}
