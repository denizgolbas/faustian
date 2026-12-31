//! A display terminal (m8yolw): no PTY, no program; what it shows is what its owner feeds it.

use faustian_term::{Exit, Output, Size, Start, Terminal};
use std::time::Duration;

fn display() -> Terminal {
    Terminal::display(Size { cols: 40, rows: 6 }, 1024, 100)
}

#[test]
fn what_is_fed_shows_line_by_line_and_reaches_a_viewer() {
    let t = display();
    assert!(t.is_display());
    assert_eq!(t.pid(), None);
    let (start, v) = t.attach(None);
    assert!(matches!(start, Start::Snapshot(_)));
    // A lone line feed starts the next line at its left, as a program's own terminal would; one
    // split from its carriage return across two feeds is not doubled.
    t.feed(b"$ ls\none\ntwo\r");
    t.feed(b"\nthree");
    let lines = t.snapshot().lines;
    assert_eq!(&lines[..4], ["$ ls", "one", "two", "three"]);
    let mut got = Vec::new();
    while let Ok(Output::Bytes { data, .. }) = v.try_recv() {
        got.extend(data);
    }
    assert_eq!(got, b"$ ls\r\none\r\ntwo\r\nthree");
    assert_eq!(t.offset(), got.len() as u64);
}

#[test]
fn it_takes_no_input_and_a_size_for_its_screen_only() {
    let t = display();
    assert!(
        t.write(b"rm -rf ~\r").is_err(),
        "a display terminal takes no input"
    );
    t.resize(Size { cols: 80, rows: 24 }).unwrap();
    assert_eq!(t.size(), Size { cols: 80, rows: 24 });
    assert_eq!(t.snapshot().size, Size { cols: 80, rows: 24 });
    assert_eq!(t.foreground(), None);
}

#[test]
fn its_end_reaches_the_viewers_and_nothing_is_shown_after_it() {
    let t = display();
    let (_, v) = t.attach(None);
    let exit = Exit {
        code: 2,
        signal: None,
        closed: false,
    };
    t.end(exit.clone());
    assert_eq!(t.exit(), Some(exit.clone()));
    assert_eq!(
        v.recv_timeout(Duration::from_secs(1)),
        Ok(Output::Exit(exit.clone()))
    );
    t.feed(b"late");
    assert_eq!(t.offset(), 0, "nothing is shown once it ended");
    t.end(Exit {
        code: 0,
        signal: None,
        closed: true,
    });
    assert_eq!(t.exit(), Some(exit), "the first end stays");
}

#[test]
fn closing_it_ends_it_at_once_as_closed() {
    let t = display();
    t.close();
    assert_eq!(
        t.wait_timeout(Duration::ZERO),
        Some(Exit {
            code: 0,
            signal: None,
            closed: true
        })
    );
}

#[test]
fn a_terminal_with_a_program_is_not_fed() {
    let t = Terminal::open(faustian_term::Spawn::program(
        if cfg!(windows) { "cmd.exe" } else { "sh" },
        if cfg!(windows) {
            &["/c", "exit 0"]
        } else {
            &["-c", "exit 0"]
        },
    ))
    .unwrap();
    assert!(!t.is_display());
    let exit = t.wait_timeout(Duration::from_secs(30)).expect("sh ends");
    let at = t.offset();
    t.feed(b"not from the program");
    t.end(Exit {
        code: 9,
        signal: None,
        closed: false,
    });
    assert_eq!(t.offset(), at);
    assert_eq!(t.exit(), Some(exit));
}
