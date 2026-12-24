//! S9 spike binary. See README.md. Windows only.

mod text;

#[cfg(windows)]
mod win;

fn main() {
    #[cfg(windows)]
    std::process::exit(win::main());
    #[cfg(not(windows))]
    {
        eprintln!("s9: Windows only ({})", text::json_str("see README.md"));
        std::process::exit(2);
    }
}
