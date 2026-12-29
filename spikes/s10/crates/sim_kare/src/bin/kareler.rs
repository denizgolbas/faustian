//! `kareler <screenshot.png> <out dir> [count] [step]`: the frame set both sides play.

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 {
        eprintln!("usage: kareler <screenshot.png> <out dir> [count=150] [step=12]");
        std::process::exit(2);
    }
    let count = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(150);
    let step = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(12);
    match sim_kare::make_frames(a[0].as_ref(), a[1].as_ref(), count, step) {
        Ok((w, h)) => println!("{count} frames, {w}x{h}, in {}", a[1]),
        Err(e) => {
            eprintln!("kareler: {e}");
            std::process::exit(1);
        }
    }
}
