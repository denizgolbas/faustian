//! `faustian-freeze`: the UI-S1.9 freeze test. Opens a GPUI window with a native top bar and
//! a web island below it, then runs the freeze cycles unattended and quits with the verdict
//! (exit 0 pass, 1 fail, 2 bad arguments, 3 could not start).

#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
mod app;
#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
mod capture;
#[cfg(target_os = "linux")]
mod host_linux;
#[cfg(target_os = "macos")]
mod host_mac;
#[cfg(windows)]
mod host_win;

fn main() {
    let args = match s1_freeze::args::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("faustian-freeze: {e}\n{}", s1_freeze::args::USAGE);
            std::process::exit(2);
        }
    };
    #[cfg(feature = "test-hooks")]
    if let Some(f) = args.fault {
        s1_freeze::fault::set(f);
        eprintln!("faustian-freeze: fault on purpose: {}", f.name());
    }
    #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
    std::process::exit(app::run(args));
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        let _ = args;
        eprintln!("faustian-freeze: Linux, Windows and macOS only");
        std::process::exit(3);
    }
}
