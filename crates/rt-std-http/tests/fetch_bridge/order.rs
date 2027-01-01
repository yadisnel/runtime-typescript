//! The requests that a client sends before the answers to others.

use std::net::Shutdown;

use super::{SHORT, Server, answer, answer_bytes, connect, film, notes, send};

/// More than wait at once.
const TOGETHER: usize = 40;

/// Files leave the socket after their answer, and what waits behind them goes on then, also when the client has closed its
/// side.
pub(super) fn requests_behind_files(server: &Server) {
    let whole = film();
    let file = "GET /film HTTP/1.1\r\nHost: a\r\nRange: bytes=0-9\r\n\r\n";
    let last = "POST /behind HTTP/1.1\r\nHost: a\r\nContent-Length: 2\r\n\r\nhiGET /after HTTP/1.1\r\nHost: a\r\n\r\n";
    for closes in [false, true] {
        let mut connection = connect(server);
        send(&mut connection, format!("{}{last}", file.repeat(TOGETHER)).as_bytes());
        if closes {
            connection.get_ref().shutdown(Shutdown::Write).expect("the end of a side");
        }
        for _ in 0..TOGETHER {
            assert_eq!(answer_bytes(&mut connection).2, whole[..10]);
        }
        assert_eq!(answer(&mut connection).2, "POST http://a/behind \"hi\" true");
        assert_eq!(answer(&mut connection).2, "GET http://a/after \"\" true");
    }
}

/// A request that runs alone knows that its client leaves, though another one waits behind it.
pub(super) fn a_client_that_leaves_with_a_request_behind(server: &Server) {
    let mut connection = connect(server);
    let left = b"POST /left HTTP/1.1\r\nHost: a\r\nContent-Length: 0\r\n\r\nGET /b HTTP/1.1\r\nHost: a\r\n\r\n";
    send(&mut connection, left);
    std::thread::sleep(SHORT / 4);
    assert_eq!(notes(server), "");
    drop(connection);
    std::thread::sleep(SHORT / 4);
    assert_eq!(notes(server), "left Client");
}
