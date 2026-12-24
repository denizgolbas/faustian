#[cfg(windows)]
mod app;
#[cfg(windows)]
mod host;

#[cfg(windows)]
fn main() {
    let args = match s1_island_win::parse_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("faustian-island-win: {e}");
            eprintln!("{}", s1_island_win::USAGE);
            std::process::exit(2);
        }
    };
    std::process::exit(app::run(args));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("faustian-island-win: the WebView2 island host only runs on Windows");
    std::process::exit(2);
}
