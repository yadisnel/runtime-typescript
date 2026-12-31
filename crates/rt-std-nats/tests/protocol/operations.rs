//! The operations and the keys. The examples of `MSG` and `HMSG` are those of the documentation of NATS.

use rt_crypto::curve25519::ed25519_verify;
use rt_std_encoding::{Base64, base64};
use rt_std_nats::nkey::{UserKey, credentials};
use rt_std_nats::proto::{Decoder, Error, Info, Message, Operation, is_subject, publish};

fn all(decoder: &mut Decoder) -> Result<Vec<Operation>, Error> {
    std::iter::from_fn(|| decoder.next_operation().transpose()).collect()
}

fn read(bytes: &[u8]) -> Result<Vec<Operation>, Error> {
    let mut decoder = Decoder::default();
    decoder.feed(bytes);
    all(&mut decoder)
}

fn message(subject: &str, reply: Option<&str>, headers: &[(&str, &str)], payload: &str) -> Message {
    Message {
        subject: subject.into(),
        reply: reply.map(str::to_owned),
        status: None,
        headers: headers.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect(),
        payload: payload.into(),
    }
}

const STREAM: &str = "INFO {\"max_payload\":1048576,\"tls_required\":true,\"nonce\":\"abc\",\"ldm\":true,\"connect_urls\":[\"a:1\",\"b:2\"]} \r\n\
    MSG FOO.BAR 9 11\r\nHello World\r\nmsg\tFOO.BAR  9 GREETING.34 11\r\nHello World\r\n\
    HMSG FOO.BAR 34 34 45\r\nNATS/1.0\r\nFoodGroup: vegetable\r\n\r\nHello World\r\n\
    HMSG FOO.BAR 9 BAZ.69 34 45\r\nNATS/1.0\r\nFoodGroup: vegetable\r\n\r\nHello World\r\n\
    PING\r\npong\r\n+OK\r\n-ERR 'Unknown Protocol Operation'\r\nMSG a 1 0\r\n\r\n\
    HMSG i 2 16 16\r\nNATS/1.0 503\r\n\r\n\r\nHMSG i 2 28 28\r\nNATS/1.0 404 No Messages\r\n\r\n\r\n";

fn expected() -> Vec<Operation> {
    let food = [("FoodGroup", "vegetable")];
    let status = |code, text: &str| Message { status: Some((code, text.into())), ..message("i", None, &[], "") };
    vec![
        Operation::Info(Info {
            max_payload: 1_048_576,
            tls_required: true,
            nonce: Some("abc".into()),
            servers: vec!["a:1".into(), "b:2".into()],
            is_leaving: true,
        }),
        Operation::Message(9, message("FOO.BAR", None, &[], "Hello World")),
        Operation::Message(9, message("FOO.BAR", Some("GREETING.34"), &[], "Hello World")),
        Operation::Message(34, message("FOO.BAR", None, &food, "Hello World")),
        Operation::Message(9, message("FOO.BAR", Some("BAZ.69"), &food, "Hello World")),
        Operation::Ping,
        Operation::Pong,
        Operation::Ok,
        Operation::Error("Unknown Protocol Operation".into()),
        Operation::Message(1, message("a", None, &[], "")),
        Operation::Message(2, status(503, "")),
        Operation::Message(2, status(404, "No Messages")),
    ]
}

#[test]
fn the_operations_are_the_same_in_pieces_of_any_length() {
    assert_eq!(read(STREAM.as_bytes()), Ok(expected()));
    for length in 1..60 {
        let mut decoder = Decoder::default();
        let mut found = Vec::new();
        for piece in STREAM.as_bytes().chunks(length) {
            decoder.feed(piece);
            found.extend(all(&mut decoder).expect("operations"));
        }
        assert_eq!(found, expected(), "{length}");
        assert!(decoder.is_empty());
        decoder.feed(b"MSG a 1 1\r\n");
        assert_eq!(decoder.next_operation(), Ok(None));
        assert!(!decoder.is_empty());
    }
}

#[test]
fn bytes_of_another_form_are_an_error() {
    for bytes in [
        "\r\n",
        "HELLO\r\n",
        "INFO\r\n",
        "INFO {\r\n",
        "INFO []\r\n",
        "MSG a 1\r\n",
        "MSG a x 1\r\n",
        "MSG a 1 -1\r\n",
        "MSG a 1 b c 1\r\n",
        "MSG a 1 1\r\nabc",
        "HMSG a 1 5\r\n",
        "HMSG a 1 5 4\r\n",
    ] {
        assert_eq!(read(bytes.as_bytes()), Err(Error::Malformed), "{bytes:?}");
    }
    assert_eq!(read(b"MSG a 1 67108865\r\n"), Err(Error::TooLong));
    assert_eq!(read(b"MSG a 1 67108864\r\n"), Ok(vec![]));
    assert_eq!(read(&vec![b'a'; 1024 * 1024 + 1]), Err(Error::TooLong));
}

#[test]
fn what_another_program_wrote_does_not_close_the_connection() {
    let one = |bytes: &[u8]| match read(bytes).as_deref() {
        Ok([Operation::Message(1, message)]) => message.clone(),
        other => panic!("a message: {other:?}"),
    };
    assert_eq!(one(b"MSG \xff 1 0\r\n\r\n").subject, "\u{fffd}");
    for (lines, status, headers) in [
        ("NATS/2.0\r\n", None, vec![]),
        ("NATS/1.0 x\r\n", None, vec![]),
        ("NATS/1.0\r\n", None, vec![]),
        ("abcd", None, vec![]),
        (
            "NATS/1.0\r\na\r\nb c: 1\r\n: 2\r\nd: \u{e9}\r\ne: 1\n2\r\nf:\r\n\r\n",
            None,
            vec![("d", "\u{e9}"), ("f", "")],
        ),
        ("NATS/1.0 503\r\n\r\n", Some((503, String::new())), vec![]),
    ] {
        let bytes = format!("HMSG a 1 {0} {0}\r\n{lines}\r\n", lines.len());
        let expected = Message { status, ..message("a", None, &headers, "") };
        assert_eq!(one(bytes.as_bytes()), expected, "{lines:?}");
    }
}

#[test]
fn a_damaged_operation_never_panics() {
    for at in 0..STREAM.len() {
        for byte in [b' ', b'0', b'9', b'\r', b'\n', b':', 0xff] {
            let mut bytes = STREAM.as_bytes().to_vec();
            bytes[at] = byte;
            let _ = read(&bytes);
        }
    }
}

#[test]
fn a_subject_has_parts_and_wildcards_only_to_subscribe() {
    for (subject, publishes, subscribes) in [
        ("a", true, true),
        ("a.b-c.ñ", true, true),
        ("$JS.API", true, true),
        ("a*.b>", true, true),
        ("a.*", false, true),
        ("*.b.>", false, true),
        (">", false, true),
        (">.a", false, false),
        ("", false, false),
        ("a..b", false, false),
        (".a", false, false),
        ("a.", false, false),
        ("a b", false, false),
        ("a\r\nPUB", false, false),
        ("a\u{0}", false, false),
    ] {
        assert_eq!((is_subject(subject, false), is_subject(subject, true)), (publishes, subscribes), "{subject:?}");
    }
}

#[test]
fn a_message_is_written_whole_or_not_at_all() {
    let write = |subject, reply, headers: &[(&str, &str)], payload: &str, most| {
        let mut out = Vec::new();
        let result = publish(subject, reply, headers, payload.as_bytes(), most, &mut out);
        assert!(result.is_ok() || out.is_empty());
        result.map(|()| String::from_utf8(out).expect("text"))
    };
    assert_eq!(write("FOO", None, &[], "Hello NATS!", 11).as_deref(), Ok("PUB FOO 11\r\nHello NATS!\r\n"));
    assert_eq!(write("FRONT.DOOR", Some("JOKE.22"), &[], "", 9).as_deref(), Ok("PUB FRONT.DOOR JOKE.22 0\r\n\r\n"));
    let headers = [("Bar", "Baz")];
    let expected = "HPUB FOO 22 33\r\nNATS/1.0\r\nBar: Baz\r\n\r\nHello NATS!\r\n";
    assert_eq!(write("FOO", None, &headers, "Hello NATS!", 33).as_deref(), Ok(expected));
    assert!(write("FOO", Some("r"), &headers, "", 99).is_ok_and(|text| text.starts_with("HPUB FOO r 22 22\r\n")));
    assert_eq!(write("FOO", None, &headers, "Hello NATS!", 32), Err(Error::Payload(32)));
    assert_eq!(write("a.*", None, &[], "", 9), Err(Error::Subject));
    // What asks for a consumer ends with its filter.
    let consumer = "$JS.API.CONSUMER.CREATE.KV_a.b.$KV.a.>";
    assert_eq!(write(consumer, None, &[], "", 9).as_deref(), Ok(format!("PUB {consumer} 0\r\n\r\n").as_str()));
    assert_eq!(write("a", Some("b c"), &[], "", 9), Err(Error::Subject));
    for header in [("", "a"), ("a:b", "c"), ("a b", "c"), ("ñ", "c"), ("a", "b\r\nc: d"), ("a", "b\n")] {
        assert_eq!(write("a", None, &[header], "", 99), Err(Error::Header), "{header:?}");
    }
}

/// The same seed as the key of an account, with its sum from `binascii.crc_hqx` of Python.
const ACCOUNT_SEED: &str = "SAAEL6GG2L2HIF7DUGZJGMRUFKXELGGYFMHF76UO2AYBG3K4YLWR3FNRDA";

/// The pair of the documentation of NATS.
const SEED: &str = "SUAEL6GG2L2HIF7DUGZJGMRUFKXELGGYFMHF76UO2AYBG3K4YLWR3FKC2Q";
const PUBLIC: &str = "UD6OU4D3CIOGIDZVL4ANXU3NWXOW5DCDE2YPZDBHPBXCVKHSODUA4FKI";

#[test]
fn a_seed_gives_its_public_key_and_signs() {
    let key = UserKey::from_seed(&format!(" {SEED}\n")).expect("a key");
    assert_eq!(key.public(), PUBLIC);
    let signature =
        base64::decode(key.sign("nonce").as_bytes(), Base64 { url: true, strict: true }).expect("base64url");
    let public = rt_std_encoding::base32::decode(PUBLIC.as_bytes(), rt_std_encoding::base32::Alphabet::Rfc4648);
    let public = public.expect("base32");
    assert!(ed25519_verify(public[1..33].try_into().expect("32 bytes"), b"nonce", &signature));
    for at in 0..SEED.len() - 1 {
        let other = if SEED.as_bytes()[at] == b'A' { "B" } else { "A" };
        let mut wrong = SEED.to_owned();
        wrong.replace_range(at..=at, other);
        assert!(UserKey::from_seed(&wrong).is_none(), "{at}");
    }
    for wrong in ["", "SUA", PUBLIC, ACCOUNT_SEED, &SEED[..56]] {
        assert!(UserKey::from_seed(wrong).is_none(), "{wrong}");
    }
}

#[test]
fn a_file_of_credentials_has_a_token_and_a_seed() {
    let text = format!(
        "-----BEGIN NATS USER JWT-----\r\neyJ0.a-b.c\r\n------END NATS USER JWT------\r\n\r\n***** IMPORTANT *****\r\n\
         -----BEGIN USER NKEY SEED-----\r\n{SEED}\r\n------END USER NKEY SEED------\r\n"
    );
    assert_eq!(credentials(&text), Some(("eyJ0.a-b.c", SEED)));
    for wrong in ["", &text[..60], &text.replace(SEED, ""), &text.replace("eyJ0.a-b.c", "")] {
        assert_eq!(credentials(wrong), None, "{wrong}");
    }
}

#[test]
fn every_error_has_its_text() {
    for (error, text) in [
        (Error::Malformed, "the server sent bytes that are not of NATS"),
        (Error::TooLong, "the server sent a message longer than the limit"),
        (Error::Server("bye".into()), "the server closed the connection: bye"),
        (Error::Subject, "the subject has an empty part, a space or a wildcard"),
        (Error::Header, "a header has a line break, or a colon in its name"),
        (Error::Payload(7), "the message is longer than the 7 bytes that the server takes"),
        (Error::Full, "too many messages wait for a connection"),
    ] {
        assert_eq!(error.to_string(), text);
    }
}
