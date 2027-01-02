//! `faustian`: see [`faustian_cli`].

fn main() {
    let code = faustian_cli::run(
        std::env::args_os()
            .map(|a| a.to_string_lossy().into_owned())
            .collect(),
    );
    std::process::exit(code);
}
