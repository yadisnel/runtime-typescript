//! The handover message (002 FR-013, data model): a body of lines `name\taddress\n`, one per descriptor in order, and the
//! reply `ok\n` or `error <reason>\n`. Encoded and decoded without I/O, on any host.

use rt_runtime::handover::{Entry, Reply, decode_body, decode_reply, encode_body, encode_reply};

#[test]
fn a_body_lists_each_descriptor_by_name_and_address() {
    let entries = vec![
        Entry { name: "http".into(), address: "0.0.0.0:8080".parse().expect("address") },
        Entry { name: "admin".into(), address: "[::1]:9000".parse().expect("address") },
    ];
    let body = encode_body(&entries);
    assert_eq!(body, b"http\t0.0.0.0:8080\nadmin\t[::1]:9000\n");
    assert_eq!(decode_body(&body), Ok(entries));
}

#[test]
fn malformed_bodies_are_refused() {
    for bad in
        [&b"http 0.0.0.0:80\n"[..], b"http\tnowhere\n", b"\t1.2.3.4:5\n", b"http\t1.2.3.4:5", b"\xff\t1.2.3.4:5\n"]
    {
        assert!(decode_body(bad).is_err(), "{bad:?}");
    }
    assert_eq!(decode_body(b""), Ok(vec![]));
}

#[test]
fn replies() {
    assert_eq!(encode_reply(&Reply::Ok), b"ok\n");
    assert_eq!(encode_reply(&Reply::Error("busy".into())), b"error busy\n");
    assert_eq!(decode_reply(b"ok\n"), Ok(Reply::Ok));
    assert_eq!(decode_reply(b"error two listeners named http\n"), Ok(Reply::Error("two listeners named http".into())));
    assert!(decode_reply(b"maybe\n").is_err());
    assert!(decode_reply(b"ok").is_err());
}
