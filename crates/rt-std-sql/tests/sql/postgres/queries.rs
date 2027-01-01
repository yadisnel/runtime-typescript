//! Queries, one after another and several at a time.

use rt_std_sql::postgres::session::{Error, Event, Failure, Session, Transaction};
use rt_std_sql::postgres::types::kind;
use rt_std_sql::value::Value;

use super::server::{complete, described, error, events, message, open, ran, ready, row, sent, tags};

const ONE: &[(&str, u32)] = &[("id", kind::INT4)];

fn fails(session: &mut Session, bytes: &[u8]) -> Error {
    session.feed(bytes);
    loop {
        match session.next_event() {
            Err(error) => return error,
            Ok(None) => panic!("no error"),
            Ok(Some(_)) => {}
        }
    }
}

/// The events without their rows and columns.
fn ends(events: &[Event]) -> Vec<String> {
    let name = |event: &Event| match event {
        Event::Started(id, _) => format!("started {id}"),
        Event::Row(id, _) => format!("row {id}"),
        Event::Done(id, rows) => format!("done {id} {rows}"),
        Event::Failed(id, failure) => format!("failed {id}: {failure}"),
        other => format!("{other:?}"),
    };
    events.iter().map(name).collect()
}

fn started(id: u64) -> String {
    format!("started {id}")
}

fn done(id: u64, rows: u64) -> String {
    format!("done {id} {rows}")
}

#[test]
fn a_query_asks_for_its_types_and_then_runs() {
    let mut session = open();
    let id = session.query("select id from t where id = $1", vec![Value::Int(7)]);
    let output = sent(&session.take_output());
    assert_eq!(
        output,
        [(b'P', b"s1\0select id from t where id = $1\0\0\0".to_vec()), (b'D', b"Ss1\0".to_vec()), (b'S', vec![]),]
    );
    assert!(events(&mut session, &described(&[kind::INT4], &[("id", kind::INT4), ("place", 869)])).is_empty());
    let output = sent(&session.take_output());
    let bind = b"\0s1\0\0\x01\0\x01\0\x01\0\0\0\x04\0\0\0\x07\0\x02\0\x01\0\0".to_vec();
    assert_eq!(output, [(b'B', bind), (b'E', b"\0\0\0\0\0".to_vec()), (b'S', vec![])]);
    let found = events(&mut session, &ran(&[row(&[Some(&[0, 0, 0, 7]), None])], "SELECT 1", b'I'));
    assert_eq!(ends(&found), [started(id), format!("row {id}"), done(id, 1)]);
    let (Event::Started(_, statement), Event::Row(_, values)) = (&found[0], &found[1]) else { panic!("{found:?}") };
    let column = &statement.columns[0];
    assert_eq!((column.name.as_str(), column.table, column.place, column.kind), ("id", 0x4001, 2, kind::INT4));
    assert_eq!(
        (values.len(), values.is_empty(), values.get(0), values.get(1), values.get(2)),
        (2, false, Some(&[0, 0, 0, 7][..]), None, None)
    );
    // The second time it goes at once.
    session.query("select id from t where id = $1", vec![Value::Null]);
    assert_eq!(tags(&session.take_output()), "BES");
}

#[test]
fn the_queries_go_together_and_their_answers_come_in_order() {
    let mut session = open();
    let first = session.query("a", vec![]);
    let second = session.query("b", vec![]);
    let third = session.query("a", vec![]);
    assert_eq!((tags(&session.take_output()).as_str(), session.pending()), ("PDS", 3));
    events(&mut session, &described(&[], ONE));
    assert_eq!(tags(&session.take_output()), "BESPDS", "the first one runs, and the second one asks for its types");
    let answers = [ran(&[], "SELECT 0", b'I'), described(&[], &[])].concat();
    assert_eq!(ends(&events(&mut session, &answers)), [started(first), done(first, 0)]);
    assert_eq!(tags(&session.take_output()), "BESBES");
    let answers = [ran(&[], "UPDATE 3", b'I'), ran(&[row(&[None])], "SELECT 1", b'I')].concat();
    let expected = [started(second), done(second, 3), started(third), format!("row {third}"), done(third, 1)];
    assert_eq!(ends(&events(&mut session, &answers)), expected);
    assert_eq!(session.pending(), 0);
}

#[test]
fn a_query_that_fails_leaves_the_connection_ready() {
    let mut session = open();
    let id = session.query("selec", vec![]);
    let more: &[(u8, &str)] =
        &[(b'P', "1"), (b'D', "d"), (b'H', "h"), (b'n', "k"), (b't', "t"), (b'c', "c"), (b'R', "r"), (b'F', "f")];
    let found = events(&mut session, &[error("42601", more), ready(b'I')].concat());
    let [Event::Failed(failed, Failure::Server(reason))] = found.as_slice() else { panic!("{found:?}") };
    assert_eq!((*failed, reason.severity.as_str(), reason.position), (id, "ERROR", Some(1)));
    let rest = [&reason.detail, &reason.hint, &reason.constraint, &reason.table, &reason.column, &reason.routine];
    assert_eq!(rest.map(|text| text.as_deref().unwrap_or("")), ["d", "h", "k", "t", "c", "r"]);
    // In the middle of its rows too.
    session.query("a", vec![]);
    events(&mut session, &described(&[], ONE));
    let found = events(&mut session, &[message(b'2', b""), row(&[None]), error("22012", &[]), ready(b'E')].concat());
    assert_eq!(ends(&found), ["started 2", "row 2", "failed 2: it failed (22012)"]);
    assert_eq!(session.transaction(), Transaction::Failed);
    session.take_output();
    session.query("a", vec![]);
    assert_eq!(tags(&session.take_output()), "BES", "the statement is still there");
}

#[test]
fn a_parameter_of_another_type_does_not_go() {
    let mut session = open();
    session.query("a", vec![Value::Int(1), Value::Bool(true)]);
    session.query("a", vec![Value::Int(1)]);
    session.query("b", vec![]);
    session.take_output();
    let found = events(&mut session, &described(&[kind::INT4, kind::INT4], &[]));
    assert_eq!(
        ends(&found),
        [
            "failed 1: the parameter $2: the value is not of the type of the database",
            "failed 2: the query has 2 parameters, and 1 were given",
        ]
    );
    assert_eq!(tags(&session.take_output()), "PDS", "the next one goes on");
}

#[test]
fn a_statement_that_is_old_is_prepared_again() {
    for reason in [error("26000", &[]), error("0A000", &[(b'R', "RevalidateCachedQuery")])] {
        let mut session = open();
        session.query("a", vec![]);
        events(&mut session, &[described(&[], ONE), ran(&[], "SELECT 0", b'I')].concat());
        let id = session.query("a", vec![]);
        session.take_output();
        assert!(events(&mut session, &[reason.clone(), ready(b'I')].concat()).is_empty());
        let output = sent(&session.take_output());
        assert_eq!((output[0].clone(), output[1].1.starts_with(b"s2\0")), ((b'C', b"Ss1\0".to_vec()), true));
        let answers = [message(b'3', b""), described(&[], ONE), ran(&[], "SELECT 0", b'I')].concat();
        assert_eq!(ends(&events(&mut session, &answers)), [started(id), done(id, 0)]);
        // Not twice for the same query.
        let id = session.query("a", vec![]);
        events(&mut session, &[reason.clone(), ready(b'I'), described(&[], ONE)].concat());
        let found = events(&mut session, &[reason.clone(), ready(b'I')].concat());
        assert!(matches!(found.as_slice(), [Event::Failed(failed, _)] if *failed == id));
        // Nor in a transaction, nor when another one ran after it.
        session.query("a", vec![]);
        events(&mut session, &[described(&[], ONE), ran(&[], "SELECT 0", b'T')].concat());
        session.query("a", vec![]);
        assert_eq!(events(&mut session, &[reason.clone(), ready(b'E')].concat()).len(), 1);
        session.query("a", vec![]);
        events(&mut session, &[described(&[], ONE), ran(&[], "SELECT 0", b'I')].concat());
        session.query("a", vec![]);
        session.query("a", vec![]);
        assert_eq!(events(&mut session, &[reason.clone(), ready(b'I')].concat()).len(), 1);
    }
    let mut session = open();
    session.query("a", vec![]);
    let late = [described(&[], ONE), message(b'2', b""), error("26000", &[]), ready(b'I')].concat();
    assert_eq!(ends(&events(&mut session, &late))[1], "failed 1: it failed (26000)", "it ran, so it does not go again");
    let mut session = open();
    session.query("a", vec![]);
    let another = [described(&[], ONE), error("0A000", &[(b'R', "other")]), ready(b'I')].concat();
    assert_eq!(events(&mut session, &another).len(), 1, "another thing that the server does not have");
}

#[test]
fn a_connection_keeps_so_many_statements() {
    let mut session = open();
    for at in 0..256 {
        session.query(&at.to_string(), vec![]);
        events(&mut session, &[described(&[], &[]), ran(&[], "SELECT 0", b'I')].concat());
    }
    session.query("0", vec![]);
    events(&mut session, &ran(&[], "SELECT 0", b'I'));
    session.take_output();
    session.query("new", vec![]);
    events(&mut session, &described(&[], &[]));
    let output = sent(&session.take_output());
    assert_eq!(output[3], (b'C', b"Ss2\0".to_vec()), "the one that nobody used for the longest time");
    events(&mut session, &[message(b'3', b""), ran(&[], "SELECT 0", b'I')].concat());
    session.query("0", vec![]);
    assert_eq!(tags(&session.take_output()), "BES");
}

#[test]
fn a_script_has_several_statements() {
    let mut session = open();
    let id = session.script("create table a (); insert into a values (1); select 1");
    assert_eq!(sent(&session.take_output())[0].0, b'Q');
    session.query("a", vec![]);
    let answers = [
        complete("CREATE TABLE"),
        complete("INSERT 0 1"),
        super::server::columns(ONE),
        row(&[Some(b"1")]),
        complete("SELECT 1"),
        message(b'I', b""),
        ready(b'I'),
    ];
    assert_eq!(ends(&events(&mut session, &answers.concat())), [done(id, 2)]);
    let id = session.script("drop table b");
    events(&mut session, &described(&[], &[]));
    events(&mut session, &ran(&[], "SELECT 0", b'I'));
    assert_eq!(
        ends(&events(&mut session, &[error("42P01", &[]), ready(b'I')].concat())),
        [format!("failed {id}: it failed (42P01)")]
    );
}

#[test]
fn a_zero_does_not_end_a_query() {
    let mut session = open();
    session.query("select 1\0; drop", vec![]);
    session.script("select 1\0; drop");
    let output = session.take_output();
    assert_eq!(sent(&output)[0].1, "s1\0select 1\u{fffd}; drop\0\0\0".as_bytes());
    assert_eq!(tags(&output), "PDS");
}

#[test]
fn the_state_of_the_transaction_is_known() {
    let mut session = open();
    assert_eq!(session.transaction(), Transaction::None);
    session.script("begin");
    events(&mut session, &[complete("BEGIN"), ready(b'T')].concat());
    assert_eq!(session.transaction(), Transaction::Open);
    session.script("commit");
    events(&mut session, &[complete("COMMIT"), ready(b'I')].concat());
    assert_eq!(session.transaction(), Transaction::None);
}

/// PostgreSQL answers `ROLLBACK`, and no error, to the `commit` of a transaction that failed.
#[test]
fn the_end_of_a_transaction_that_failed_gives_its_error() {
    let mut session = open();
    let mut run = |text: &str, answer: Vec<u8>, state: u8| {
        session.script(text);
        ends(&events(&mut session, &[answer, ready(state)].concat()))
    };
    run("start transaction", complete("START TRANSACTION"), b'T');
    run("a", error("40001", &[]), b'E');
    run("b", error("25P02", &[]), b'E');
    assert_eq!(run("commit", complete("ROLLBACK"), b'I'), ["failed 4: it failed (40001)"]);
    run("start transaction", complete("START TRANSACTION"), b'T');
    run("a", error("23505", &[]), b'E');
    assert_eq!(run("rollback", complete("ROLLBACK"), b'I'), ["done 7 0"], "that is what the program asked for");
    run("start transaction", complete("START TRANSACTION"), b'T');
    run("a", error("23505", &[]), b'E');
    run("rollback to savepoint rt_1", complete("ROLLBACK"), b'T');
    assert_eq!(run("commit", complete("COMMIT"), b'I'), ["done 11 0"]);
}

#[test]
fn data_goes_to_a_copy_and_comes_from_it() {
    let mut session = open();
    let id = session.start_copy("copy t from stdin");
    session.query("a", vec![]);
    session.copy(b"early");
    session.take_output();
    events(&mut session, &described(&[], &[]));
    assert_eq!(tags(&session.take_output()), "BES", "the next one waits");
    let answers = [message(b'2', b""), message(b'G', &[1, 0, 1, 0, 1])].concat();
    let found = events(&mut session, &answers);
    assert_eq!(found[1], Event::CopyIn(id));
    session.copy(b"abc");
    session.end_copy(None);
    session.end_copy(None);
    session.copy(b"late");
    assert_eq!(sent(&session.take_output()), [(b'd', b"abc".to_vec()), (b'c', vec![]), (b'S', vec![])]);
    let found = events(&mut session, &[complete("COPY 12"), ready(b'I')].concat());
    assert_eq!(found, [Event::Done(id, 12)]);
    assert_eq!(tags(&session.take_output()), "PDS");
    let mut session = open();
    let id = session.start_copy("copy t to stdout");
    let answers = [
        described(&[], &[]),
        message(b'2', b""),
        message(b'H', &[1, 0, 1, 0, 1]),
        message(b'd', b"x"),
        message(b'c', b""),
        complete("COPY 1"),
        ready(b'I'),
    ];
    let found = events(&mut session, &answers.concat());
    assert_eq!(found[1..], [Event::CopyData(id, b"x".to_vec()), Event::Done(id, 1)]);
}

#[test]
fn a_copy_that_fails_ends_once() {
    let start = || {
        let mut session = open();
        session.start_copy("copy t from stdin");
        events(&mut session, &[described(&[], &[]), message(b'2', b""), message(b'G', &[1, 0, 0])].concat());
        session.take_output();
        session
    };
    let mut session = start();
    assert!(events(&mut session, &error("22P04", &[])).is_empty());
    assert_eq!(tags(&session.take_output()), "S", "the server waits for it");
    session.copy(b"late");
    session.end_copy(None);
    assert!(session.take_output().is_empty());
    assert_eq!(events(&mut session, &ready(b'I')).len(), 1);
    let mut session = start();
    session.end_copy(Some("no\0more"));
    assert_eq!(sent(&session.take_output()), [(b'f', b"nomore\0".to_vec()), (b'S', vec![])]);
    assert_eq!(events(&mut session, &[error("57014", &[]), ready(b'I')].concat()).len(), 1);
    assert!(session.take_output().is_empty());
    assert_eq!(fails(&mut start(), &ready(b'I')), Error::Malformed, "nobody ended the data");
    assert_eq!(fails(&mut start(), &message(b'G', &[1, 0, 0])), Error::Malformed);
}

#[test]
fn notices_and_notifications_come_at_any_time() {
    let mut session = open();
    let notice = [b'N', 0, 0, 0, 15, b'S', b'W', 0, b'M', b'h', b'e', b'y', b'!', 0, 0, 0];
    let found = events(&mut session, &[message(b'A', b"\0\0\0\x07jobs\0new\0"), notice[..15].to_vec()].concat());
    assert_eq!(found, [Event::Notification("jobs".into(), "new".into())]);
    assert_eq!(fails(&mut session, &notice[15..]), Error::Malformed, "bytes after the end of the notice");
    let mut session = open();
    let found = events(&mut session, &message(b'N', b"SWARNING\0Mhey\0\0"));
    let [Event::Notice(notice)] = found.as_slice() else { panic!("{found:?}") };
    assert_eq!((notice.severity.as_str(), notice.message.as_str()), ("WARNING", "hey"));
}

/// A connection whose query or `COPY` is on its way.
fn running(is_copy: bool) -> Session {
    let mut session = open();
    if is_copy {
        session.start_copy("a");
    } else {
        session.query("a", vec![]);
    }
    events(&mut session, &described(&[], ONE));
    session
}

#[test]
fn a_server_that_ends_or_answers_another_thing_ends_the_connection() {
    let bound = message(b'2', b"");
    let fatal = message(b'E', b"SFATAL\0C57P01\0Mbye\0\0");
    let mut session = open();
    session.query("a", vec![]);
    assert!(matches!(fails(&mut session, &fatal), Error::Server(reason) if reason.code == "57P01"));
    assert!(matches!(fails(&mut open(), &error("08000", &[])), Error::Server(_)), "nobody asked");
    for wrong in [
        ready(b'x'),
        message(b'Z', b""),
        message(b'Z', b"II"),
        message(b'?', b""),
        message(b'G', &[1, 0, 0]),
        message(b'H', &[1, 0, 0]),
        message(b'd', b""),
        message(b'c', b""),
        row(&[]),
        row(&[None, None]),
        message(b't', &[0, 0]),
        message(b'1', b""),
        message(b'D', &[0, 1, 0, 0, 0, 9, 1]),
        message(b'K', &[0; 8]),
        message(b'C', b"no end"),
        super::server::auth(0, b""),
        vec![b'D', 0, 0, 0, 3],
        vec![b'D', 0x7F, 0xFF, 0xFF, 0xFF],
        message(b'v', b""),
    ] {
        assert_eq!(fails(&mut running(false), &[bound.clone(), wrong].concat()), Error::Malformed);
    }
    assert_eq!(events(&mut running(true), &[bound, message(b'H', &[1, 0, 0])].concat()).len(), 1);
}

#[test]
fn the_answers_have_their_order() {
    let bound = message(b'2', b"");
    assert_eq!(fails(&mut open(), &ready(b'I')), Error::Malformed);
    for wrong in
        [[message(b'I', b""), ready(b'I')].concat(), complete("SELECT 0"), ready(b'I'), [bound.clone(), bound].concat()]
    {
        assert_eq!(fails(&mut running(false), &wrong), Error::Malformed, "the parameters go once, and first");
    }
    let mut session = open();
    session.query("a", vec![]);
    assert_eq!(fails(&mut session, &message(b'2', b"")), Error::Malformed, "it did not go yet");
}

#[test]
fn the_answers_come_in_pieces_of_any_length() {
    let answers = [described(&[], ONE), ran(&[row(&[Some(&[0, 0, 0, 7])])], "SELECT 1", b'I')].concat();
    for piece in [1, 2, 3, 7] {
        let mut session = open();
        session.query("a", vec![]);
        let found: Vec<Event> = answers.chunks(piece).flat_map(|bytes| events(&mut session, bytes)).collect();
        assert_eq!(ends(&found), ["started 1", "row 1", "done 1 1"]);
    }
}

#[test]
fn a_query_that_is_described_does_not_run() {
    let mut session = open();
    let id = session.describe("select id from t where id = $1");
    assert_eq!(tags(&session.take_output()), "PDS");
    let got = events(&mut session, &described(&[kind::INT4], ONE));
    let [Event::Described(one, statement)] = got.as_slice() else { panic!("{got:?}") };
    assert_eq!((*one, statement.parameters.as_slice(), statement.columns.len()), (id, &[kind::INT4][..], 1));
    assert_eq!(tags(&session.take_output()), "");
    // The server has it ready, and the second time it says nothing.
    let again = session.describe("select id from t where id = $1");
    assert_eq!(tags(&session.take_output()), "");
    let got = events(&mut session, &[]);
    assert!(matches!(got.as_slice(), [Event::Described(one, _)] if *one == again), "{got:?}");
    let refused = session.describe("selec");
    session.take_output();
    let got = events(&mut session, &[error("42601", &[]), ready(b'I')].concat());
    assert!(matches!(got.as_slice(), [Event::Failed(one, _)] if *one == refused), "{got:?}");
    assert_eq!(session.pending(), 0);
}
