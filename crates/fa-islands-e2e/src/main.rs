//! `faustian-islands-e2e`: see `fa_islands_e2e` (lib.rs).

fn main() {
    let args = match fa_islands_e2e::args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("faustian-islands-e2e: {e}\n{}", fa_islands_e2e::args::USAGE);
            std::process::exit(2);
        }
    };
    std::process::exit(run(args));
}

#[cfg(any(target_os = "linux", windows))]
fn run(args: fa_islands_e2e::args::Args) -> i32 {
    fa_islands_e2e::app::run(args)
}

#[cfg(not(any(target_os = "linux", windows)))]
fn run(_args: fa_islands_e2e::args::Args) -> i32 {
    eprintln!("faustian-islands-e2e: hosts for Linux (WebKitGTK) and Windows (WebView2) only");
    2
}
