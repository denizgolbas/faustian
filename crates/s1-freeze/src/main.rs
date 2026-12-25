//! `faustian-freeze`: the UI-S1.9 freeze test. Opens a GPUI window with a native top bar and
//! a web island below it, then runs the freeze cycles unattended and quits with the verdict
//! (exit 0 pass, 1 fail, 2 bad arguments, 3 could not start).

#[cfg(any(target_os = "linux", windows))]
mod app;
#[cfg(any(target_os = "linux", windows))]
mod capture;
#[cfg(target_os = "linux")]
mod host_linux;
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
    #[cfg(any(target_os = "linux", windows))]
    std::process::exit(app::run(args));
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = args;
        // macOS: GPUI 0.3.0 composites a web view beneath GPUI content (`NativeView`), so a
        // native popup covers it without a freeze. See spikes/8vqsp0/RAPOR.md.
        eprintln!("faustian-freeze: Linux and Windows only (macOS: see the report)");
        std::process::exit(3);
    }
}
