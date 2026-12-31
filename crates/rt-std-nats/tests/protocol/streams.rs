//! `JetStream` and its buckets.

use rt_json_core::{Object, Value, parse};
use rt_std_nats::jetstream::{
    Answer, Delivery, Error, Published, consumer, header_name, is_name, message_get, next, published, reply, stream,
};
use rt_std_nats::kv::{Bucket, DELETE, Entry};
use rt_std_nats::proto::Message;
use rt_std_nats::pull::{Pull, Request, Taken};

#[test]
fn each_request_has_its_subject() {
    assert_eq!(stream("CREATE", "ORDERS"), "$JS.API.STREAM.CREATE.ORDERS");
    assert_eq!(message_get("ORDERS"), "$JS.API.STREAM.MSG.GET.ORDERS");
    assert_eq!(next("ORDERS", "NEW"), "$JS.API.CONSUMER.MSG.NEXT.ORDERS.NEW");
    let mut config = Object::new();
    config.insert("ack_policy", "explicit");
    let (subject, content) = consumer("S", "C", config.clone());
    assert_eq!(subject, "$JS.API.CONSUMER.CREATE.S.C");
    assert_eq!(content, r#"{"stream_name":"S","config":{"ack_policy":"explicit","name":"C"}}"#);
    config.insert("filter_subject", "a.>");
    assert_eq!(consumer("S", "C", config).0, "$JS.API.CONSUMER.CREATE.S.C.a.>");
    for (name, expected) in [
        ("ORDERS-1_ñ", true),
        ("", false),
        ("a.b", false),
        ("a b", false),
        ("*", false),
        (">", false),
        ("a/b", false),
        ("a\\", false),
        ("a\n", false),
    ] {
        assert_eq!(is_name(name), expected, "{name:?}");
    }
}

#[test]
fn a_reply_is_a_value_or_an_error() {
    assert_eq!(reply(br#"{"a":1}"#).map(|value| value.get("a").and_then(Value::as_u64)), Ok(Some(1)));
    let error = reply(br#"{"error":{"code":404,"err_code":10059,"description":"stream not found"}}"#).unwrap_err();
    assert_eq!(error, Error::Server { code: 404, error: 10059, text: "stream not found".into() });
    assert_eq!(error.to_string(), "JetStream refused the request: stream not found (404, 10059)");
    assert_eq!(reply(br#"{"error":{}}"#), Err(Error::Server { code: 0, error: 0, text: String::new() }));
    assert_eq!((reply(b"x"), reply(b"[]")), (Err(Error::Malformed), Err(Error::Malformed)));
    assert_eq!(Error::Malformed.to_string(), "the reply is not one of JetStream");
    let place = |sequence, is_duplicate| Published { stream: "S".into(), sequence, is_duplicate };
    assert_eq!(published(br#"{"stream":"S","seq":7}"#), Ok(place(7, false)));
    assert_eq!(published(br#"{"stream":"S","seq":7,"duplicate":true}"#), Ok(place(7, true)));
    for wrong in [&br#"{"seq":7}"#[..], br#"{"stream":"S"}"#, b""] {
        assert_eq!(published(wrong), Err(Error::Malformed));
    }
}

#[test]
fn the_subject_of_an_acknowledgement_tells_of_the_message() {
    let expected =
        Delivery { stream: "S".into(), consumer: "C".into(), delivered: 2, sequence: 30, time: 5, pending: 6 };
    for subject in ["$JS.ACK.S.C.2.30.4.5.6", "$JS.ACK.dom.acc.S.C.2.30.4.5.6", "$JS.ACK.dom.acc.S.C.2.30.4.5.6.xyz"] {
        assert_eq!(Delivery::read(subject).as_ref(), Some(&expected), "{subject}");
    }
    for subject in [
        "_INBOX.a",
        "$JS.ACK.S.C.2.30.4.5",
        "$JS.ACK.a.S.C.2.30.4.5.6",
        "$JS.ACK.S.C.x.30.4.5.6",
        "$JS.ACK.S.C.2.30.4.5.x",
    ] {
        assert_eq!(Delivery::read(subject), None, "{subject}");
    }
    let answers = [Answer::Ack, Answer::Nak(None), Answer::Nak(Some(5_000_000)), Answer::Term].map(Answer::payload);
    assert_eq!(answers, ["+ACK", "-NAK", r#"-NAK {"delay":5000000}"#, "+TERM"]);
}

fn status(code: u16, text: &str, left: Option<&str>) -> Message {
    let headers = left.map(|left| ("Nats-Pending-Messages".to_owned(), left.to_owned()));
    Message { status: Some((code, text.into())), headers: headers.into_iter().collect(), ..Message::default() }
}

#[test]
fn a_pull_counts_the_messages_on_their_way() {
    let request = Request { batch: 10, expires: 7_000_000_000, heartbeat: None };
    assert_eq!(request.payload(), r#"{"batch":10,"expires":7000000000}"#);
    assert_eq!(
        Request { heartbeat: Some(9), ..request }.payload(),
        r#"{"batch":10,"expires":7000000000,"idle_heartbeat":9}"#
    );
    let mut pull = Pull::new(10);
    for missing in [9, 8, 7, 6] {
        assert_eq!((pull.take(&Message::default()), pull.missing(), pull.refill()), (Taken::Message, missing, None));
    }
    assert_eq!(pull.take(&status(100, "Idle Heartbeat", None)), Taken::Heartbeat);
    pull.take(&Message::default());
    assert_eq!((pull.missing(), pull.refill(), pull.missing()), (5, Some(5), 10));
    assert_eq!((pull.take(&status(408, "Request Timeout", Some("4"))), pull.missing()), (Taken::End, 6));
    assert_eq!((pull.take(&status(409, "Message Size Exceeds MaxBytes", Some("99"))), pull.missing()), (Taken::End, 0));
    assert_eq!(pull.refill(), Some(10));
    assert_eq!((pull.take(&status(404, "No Messages", None)), pull.missing()), (Taken::End, 0));
    pull.refill();
    for text in ["Leadership Change", "Server Shutdown", "Batch Completed", "Exceeded MaxWaiting"] {
        assert_eq!(pull.take(&status(409, text, Some("1"))), Taken::End, "{text}");
    }
    for (code, text) in [(409, "Consumer Deleted"), (409, "Consumer is push based"), (400, "Bad Request")] {
        assert_eq!(pull.take(&status(code, text, None)), Taken::Failed(format!("{code} {text}")));
    }
    assert_eq!(pull.missing(), 6);
    pull.reset();
    assert_eq!(pull.refill(), Some(10));
    pull.reset();
    assert_eq!((pull.take(&Message::default()), pull.missing()), (Taken::Message, 0));
}

fn bucket() -> Bucket {
    Bucket::new("cfg").expect("a bucket")
}

#[test]
fn a_bucket_is_a_stream_with_a_subject_for_each_key() {
    let bucket = bucket();
    let config = parse(bucket.config().as_bytes()).expect("JSON");
    assert_eq!(config.get("name").and_then(Value::as_str), Some("KV_cfg"));
    assert_eq!(config.get("subjects").and_then(Value::as_array).map(|list| list[0].as_str()), Some(Some("$KV.cfg.>")));
    assert_eq!(config.get("max_msgs_per_subject").and_then(Value::as_u64), Some(1));
    assert_eq!(bucket.subject("a.b/c=_-1").as_deref(), Some("$KV.cfg.a.b/c=_-1"));
    assert_eq!(bucket.get("k").as_deref(), Some(r#"{"last_by_subj":"$KV.cfg.k"}"#));
    for key in ["", ".a", "a.", "a..b", "a b", "a*", "*", ">", "ñ"] {
        assert_eq!((bucket.subject(key), bucket.get(key)), (None, None), "{key}");
    }
    for name in ["", "a.b", "a b", "a/b", "ñ"] {
        assert_eq!(Bucket::new(name), None, "{name}");
    }
    let filter = |filter| {
        bucket.watch(filter).map(|config| config.get("filter_subject").and_then(Value::as_str).map(str::to_owned))
    };
    assert_eq!(filter(None), Some(Some("$KV.cfg.>".into())));
    assert_eq!(filter(Some("a.*")), Some(Some("$KV.cfg.a.*".into())));
    assert_eq!(filter(Some("a..b")), None);
}

#[test]
fn the_reply_to_a_key_is_its_last_change() {
    let bucket = bucket();
    let entry = |value: Option<&[u8]>| Entry { key: "a.b".into(), value: value.map(<[u8]>::to_vec), revision: 4 };
    let read =
        |more: &str| bucket.entry(format!(r#"{{"message":{{"subject":"$KV.cfg.a.b","seq":4{more}}}}}"#).as_bytes());
    assert_eq!(read(r#","data":"aGk=""#), Ok(Some(entry(Some(b"hi")))));
    assert_eq!(read(""), Ok(Some(entry(Some(b"")))));
    // `NATS/1.0`, `KV-Operation: DEL` and an empty line, in base64.
    assert_eq!(read(r#","hdrs":"TkFUUy8xLjANCktWLU9wZXJhdGlvbjogREVMDQoNCg==""#), Ok(Some(entry(None))));
    assert_eq!(read(r#","hdrs":"aGk=""#), Ok(Some(entry(Some(b"")))), "headers that another program wrote");
    assert_eq!(read(r#","data":"?""#), Err(Error::Malformed));
    for wrong in [
        "{}",
        r#"{"message":{"seq":1}}"#,
        r#"{"message":{"subject":"$KV.cfg.a"}}"#,
        r#"{"message":{"subject":"$KV.other.a","seq":1}}"#,
    ] {
        assert_eq!(bucket.entry(wrong.as_bytes()), Err(Error::Malformed), "{wrong}");
    }
    assert_eq!(bucket.entry(br#"{"error":{"code":404,"err_code":10037}}"#), Ok(None));
    assert!(matches!(
        bucket.entry(br#"{"error":{"code":404,"err_code":10059}}"#),
        Err(Error::Server { error: 10059, .. })
    ));
}

#[test]
fn a_message_of_a_watch_is_a_change() {
    let headers = |value: &str| vec![("KV-Operation".to_owned(), value.to_owned())];
    let message = Message {
        subject: "$KV.cfg.k".into(),
        reply: Some("$JS.ACK.KV_cfg.C.1.12.3.4.5".into()),
        payload: b"v".to_vec(),
        ..Message::default()
    };
    let entry = |value: Option<&[u8]>| Some(Entry { key: "k".into(), value: value.map(<[u8]>::to_vec), revision: 12 });
    let change = |message: Message| bucket().change(message);
    assert_eq!(change(message.clone()), entry(Some(b"v")));
    assert_eq!(change(Message { headers: headers("PUT"), ..message.clone() }), entry(Some(b"v")));
    for operation in [DELETE[0].1, "PURGE"] {
        assert_eq!(change(Message { headers: headers(operation), ..message.clone() }), entry(None));
    }
    assert_eq!(change(Message { reply: None, ..message.clone() }), None);
    assert_eq!(change(Message { subject: "other".into(), ..message }), None);
}

#[test]
fn a_header_of_the_server_has_the_name_that_it_looks_for() {
    let names = [
        "Nats-Msg-Id",
        "Nats-Expected-Stream",
        "Nats-Expected-Last-Msg-Id",
        "Nats-Expected-Last-Sequence",
        "Nats-Expected-Last-Subject-Sequence",
        "Nats-Rollup",
        "Nats-TTL",
        "Nats-Schedule-TTL",
    ];
    for name in names {
        assert_eq!(header_name(&name.to_lowercase()), name);
        assert_eq!(header_name(name), name);
    }
    for name in ["x-one", "traceparent", "nats", "ñats-a", "", "X-Nats-Msg-Id"] {
        assert_eq!(header_name(name), name);
    }
    assert_eq!(header_name("nats--a"), "Nats--A");
}
