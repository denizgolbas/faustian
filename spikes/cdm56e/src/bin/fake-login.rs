//! Stand-in for `claude login` / `codex login`: needs a real TTY, prints a
//! prompt, reads a code, exits 0 for the right code and 1 otherwise.
use std::io::{BufRead, IsTerminal, Write};

fn main() {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        eprintln!("fake-login: not a terminal");
        std::process::exit(3);
    }
    let want = std::env::args().nth(1).unwrap_or_else(|| "ok-code".into());
    print!("\x1b[1mFake Tool sign-in\x1b[0m\r\nOpen the link, then paste code: ");
    std::io::stdout().flush().unwrap();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).unwrap();
    if line.trim() == want {
        print!("\r\n\x1b[32mLogged in.\x1b[0m\r\n");
        std::process::exit(0);
    }
    print!("\r\n\x1b[31mWrong code.\x1b[0m\r\n");
    std::process::exit(1);
}
