//! The cursor readers on in-memory streams cut every way.

use faustian_hub_wire::reader::{ConnReader, Incoming, LineReader, ReadEnd};
use faustian_proto::{ErrorCode, Framing, Msg};
mod support;

use support::Chunked;

async fn lines(data: &[u8], chunk: usize, max: usize) -> (Vec<String>, u64) {
    let mut r = LineReader::with_max_line(Chunked::new(data.to_vec(), chunk), max);
    let mut v = Vec::new();
    while let Some(l) = r.next_line().await.unwrap() {
        v.push(String::from_utf8(l).unwrap());
    }
    (v, r.skipped())
}

#[tokio::test]
async fn lines_come_out_the_same_however_they_are_cut() {
    let data = b"{\"a\":1}\n\n{\"b\":2}\r\n   \n{\"c\":3}\n";
    for chunk in [1, 2, 3, 7, 64 * 1024] {
        let (got, skipped) = lines(data, chunk, 100).await;
        assert_eq!(
            got,
            ["{\"a\":1}", "{\"b\":2}", "{\"c\":3}"],
            "chunk {chunk}"
        );
        assert_eq!(skipped, 0);
    }
}

#[tokio::test]
async fn an_agent_line_over_the_limit_is_skipped_and_the_next_ones_kept() {
    let long = "x".repeat(100);
    // Refused at its newline (the whole line in one read), and refused before its newline (cut
    // into small reads): either way the lines after it survive, also those in the same read.
    let data = format!("{{\"a\":1}}\n{long}\n{{\"b\":2}}\n{long}{long}\n{{\"c\":3}}\n");
    for chunk in [1, 5, 7, 64, 64 * 1024] {
        let (got, skipped) = lines(data.as_bytes(), chunk, 20).await;
        assert_eq!(
            got,
            ["{\"a\":1}", "{\"b\":2}", "{\"c\":3}"],
            "chunk {chunk}"
        );
        assert_eq!(skipped, 2, "chunk {chunk}");
    }
}

#[tokio::test]
async fn the_connection_reader_detects_the_framing() {
    // NDJSON, with white space before the first brace (a person typing into socat).
    let mut r = ConnReader::new(Chunked::new(
        b"  \n{\"t\":\"bye\",\"code\":\"TIMEOUT\"}\n".to_vec(),
        3,
    ));
    let Ok(Incoming::Msg(Msg::Bye(b))) = r.next().await else {
        panic!()
    };
    assert_eq!(b.code, ErrorCode::Timeout);
    assert_eq!(r.framing(), Some(Framing::Ndjson));

    // Framed: the magic, then frames.
    let mut bytes = faustian_proto::frame::magic().to_vec();
    faustian_proto::frame::encode(&faustian_proto::frame::Frame::Ping(9), &mut bytes).unwrap();
    let mut r = ConnReader::new(Chunked::new(bytes, 1));
    assert!(matches!(r.next().await, Ok(Incoming::Ping(9))));
    assert_eq!(r.framing(), Some(Framing::Framed));

    // Neither: closed without a bye (the peer's framing is not known).
    let mut r = ConnReader::new(Chunked::new(b"GET / HTTP/1.1\r\n".to_vec(), 64));
    assert!(matches!(
        r.next().await,
        Err(ReadEnd::Fatal { bye: None, .. })
    ));
}
