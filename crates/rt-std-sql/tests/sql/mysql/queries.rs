//! Queries, one after another.

use rt_std_sql::mysql::session::{Error, Event, Failure, Session};
use rt_std_sql::mysql::types::kind;
use rt_std_sql::value::Value;

use super::server::{column, commands, end, error, events, finish, found, id, ok, open, packets, prepared, row, sent};

const MORE: u16 = 8;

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

fn ends(events: &[Event]) -> Vec<String> {
    let name = |event: &Event| match event {
        Event::Started(id, _) => format!("started {id}"),
        Event::Row(id, _) => format!("row {id}"),
        Event::Done { id, rows, last_id } => format!("done {id} {rows} {last_id:?}"),
        Event::Failed(id, failure) => format!("failed {id}: {failure}"),
        other => format!("{other:?}"),
    };
    events.iter().map(name).collect()
}

/// Prepares and runs a query without parameters.
fn run(session: &mut Session, text: &str, number: u8) {
    session.query(text, vec![]);
    events(session, &packets(1, &prepared(number, 0, 0)));
    events(session, &packets(1, &[ok(0, 0)]));
    session.take_output();
}

#[test]
fn a_query_is_prepared_and_then_runs() {
    let mut session = open();
    let query = session.query("select id from t where a = ? and b = ?", vec![Value::Null, Value::Text("foo".into())]);
    assert_eq!(sent(&mut session), [(0, b"\x16select id from t where a = ? and b = ?".to_vec())]);
    assert!(events(&mut session, &packets(1, &prepared(1, 2, 1))).is_empty());
    let body = b"\x17\x01\0\0\0\0\x01\0\0\0\x01\x01\x06\0\xfd\0\x03foo".to_vec();
    assert_eq!(sent(&mut session), [(0, body)]);
    let got = events(&mut session, &packets(1, &found(&[7, 8])));
    assert_eq!(ends(&got), ["started 1", "row 1", "row 1", "done 1 2 None"]);
    let (Event::Started(_, columns), Event::Row(_, row)) = (&got[0], &got[1]) else { panic!("{got:?}") };
    let others = [column("a", kind::STRING, 45, 0), column("b", kind::LONG, 63, 32)];
    let first = &columns[0];
    assert_eq!(
        (first.name.as_str(), first.table.as_str(), first.kind, first.is_binary, first.is_unsigned),
        ("id", "table", kind::LONG, true, false)
    );
    assert_eq!((query, row.get(0)), (1, Some(&[7, 0, 0, 0][..])));
    // The second time it goes at once.
    session.query("select id from t where a = ? and b = ?", vec![Value::Null, Value::Null]);
    assert_eq!(commands(&mut session), [0x17]);
    let got = events(&mut session, &packets(1, &[&[vec![2]], &others[..], &[end()]].concat()));
    let Event::Started(_, columns) = &got[0] else { panic!("{got:?}") };
    assert_eq!(
        columns.iter().map(|column| (column.is_binary, column.is_unsigned)).collect::<Vec<_>>(),
        [(false, false), (true, true)]
    );
}

#[test]
fn the_queries_go_one_after_another() {
    let mut session = open();
    session.query("a", vec![]);
    session.query("b", vec![]);
    session.script("c; d");
    assert_eq!((commands(&mut session), session.pending()), (vec![0x16], 3));
    events(&mut session, &packets(1, &prepared(1, 0, 0)));
    assert_eq!(commands(&mut session), [0x17]);
    assert_eq!(ends(&events(&mut session, &packets(1, &[ok(3, 9)]))), ["done 1 3 Some(9)"]);
    assert_eq!(commands(&mut session), [0x16]);
    assert_eq!(ends(&events(&mut session, &packets(1, &[error(1064)]))), ["failed 2: it failed (1064, 42000)"]);
    assert_eq!(sent(&mut session), [(0, b"\x03c; d".to_vec())]);
    let text =
        [vec![1], id(), vec![1, b'7'], vec![0], vec![0xFB], finish(0xFE, 0, 0, MORE), finish(0, 2, 5, MORE), ok(1, 0)];
    assert_eq!(
        ends(&events(&mut session, &packets(1, &text))),
        ["done 3 3 Some(5)"],
        "nobody reads the rows of a script"
    );
    session.script("x");
    assert_eq!(ends(&events(&mut session, &packets(1, &[error(1064)]))), ["failed 4: it failed (1064, 42000)"]);
    assert_eq!(session.pending(), 0);
}

/// A deadlock undoes the whole transaction, and what came after it would be kept by itself.
#[test]
fn nothing_runs_after_a_deadlock_until_the_end_of_its_transaction() {
    const DEADLOCK: u16 = 1213;
    const OPEN: u16 = 3;
    let mut session = open();
    let start = |session: &mut Session| {
        session.script("start transaction");
        events(session, &packets(1, &[finish(0, 0, 0, OPEN)]));
        session.script("a");
        assert_eq!(ends(&events(session, &packets(1, &[error(DEADLOCK)]))).len(), 1);
        session.take_output();
    };
    start(&mut session);
    session.query("b", vec![]);
    session.script("rollback to savepoint rt_1");
    assert_eq!(
        (ends(&events(&mut session, &[])), commands(&mut session)),
        (vec!["failed 3: it failed (1213, 42000)".to_owned(), "failed 4: it failed (1213, 42000)".to_owned()], vec![])
    );
    session.script("commit");
    assert_eq!(ends(&events(&mut session, &packets(1, &[ok(0, 0)]))), ["failed 5: it failed (1213, 42000)"]);
    assert!(!session.is_in_transaction());
    start(&mut session);
    session.script("rollback");
    assert_eq!(ends(&events(&mut session, &packets(1, &[ok(0, 0)]))), ["done 8 0 None"]);
    session.script("c");
    assert_eq!(ends(&events(&mut session, &packets(1, &[error(DEADLOCK)]))), ["failed 9: it failed (1213, 42000)"]);
    session.script("d");
    assert_eq!(ends(&events(&mut session, &packets(1, &[ok(0, 0)]))), ["done 10 0 None"], "there was no transaction");
}

#[test]
fn a_procedure_gives_several_results() {
    let mut session = open();
    session.query("call p()", vec![]);
    events(&mut session, &packets(1, &prepared(1, 0, 0)));
    let answers =
        [vec![1], id(), row(1), finish(0xFE, 0, 0, MORE), vec![1], id(), row(2), finish(0xFE, 0, 0, MORE), ok(0, 0)];
    let expected = ["started 1", "row 1", "started 1", "row 1", "done 1 2 None"];
    assert_eq!(ends(&events(&mut session, &packets(1, &answers))), expected);
    session.query("call p()", vec![]);
    let late = [vec![1], id(), finish(0xFE, 0, 0, MORE), error(1615)];
    assert_eq!(
        ends(&events(&mut session, &packets(1, &late))),
        ["started 2", "failed 2: it failed (1615, 42000)"],
        "it does not run twice"
    );
}

#[test]
fn an_error_among_the_rows_ends_the_query() {
    let mut session = open();
    session.query("a", vec![]);
    events(&mut session, &packets(1, &prepared(1, 0, 1)));
    let got = events(&mut session, &packets(1, &[vec![1], id(), row(1), error(3024)]));
    assert_eq!(ends(&got), ["started 1", "row 1", "failed 1: it failed (3024, 42000)"]);
    session.take_output();
    session.query("a", vec![]);
    assert_eq!(commands(&mut session), [0x17]);
    let got = events(&mut session, &packets(1, &[vec![1], id(), row(1), error(1615)]));
    assert_eq!(ends(&got)[2], "failed 2: it failed (1615, 42000)", "it does not run twice");
}

#[test]
fn a_row_says_which_values_are_null() {
    for count in [6, 7, 14, 15] {
        let mut session = open();
        session.query("a", vec![]);
        events(&mut session, &packets(1, &prepared(1, 0, 0)));
        // The last one has its bit after two that count for nothing.
        let mut null = vec![0; 1 + (count + 9) / 8];
        null[1 + (count + 1) / 8] = 1 << ((count + 1) % 8);
        null.extend(vec![0; 4 * (count - 1)]);
        let mut answers = vec![vec![u8::try_from(count).expect("a count")]];
        answers.extend((0..count).map(|_| id()));
        answers.extend([null, end()]);
        let got = events(&mut session, &packets(1, &answers));
        let Event::Row(_, row) = &got[1] else { panic!("{got:?}") };
        let values: Vec<bool> = (0..count).map(|at| row.get(at).is_some()).collect();
        assert_eq!(values, (0..count).map(|at| at + 1 < count).collect::<Vec<_>>());
    }
}

#[test]
fn a_text_of_16_mib_is_not_the_end_of_a_script() {
    let mut session = open();
    session.script("a");
    let text = [&[0xFE, 0, 0, 0, 1, 0, 0, 0, 0][..], &vec![b'a'; 1 << 24]].concat();
    let (first, second) = text.split_at(0xFF_FFFF);
    let answers = [vec![1], id(), first.to_vec(), second.to_vec(), end()];
    assert_eq!(ends(&events(&mut session, &packets(1, &answers))), ["done 1 0 None"]);
}

#[test]
fn a_query_that_cannot_go_fails_alone() {
    let mut session = open();
    session.query("a", vec![Value::Time(-1)]);
    session.query("a", vec![Value::Int(1), Value::Int(2)]);
    session.query("a", vec![Value::Int(1)]);
    session.take_output();
    let got = events(&mut session, &packets(1, &prepared(1, 1, 0)));
    let expected = [
        "failed 1: the parameter 1: the value is not of the type of the database",
        "failed 2: the query has 1 parameters, and 2 were given",
    ];
    assert_eq!((ends(&got), commands(&mut session)), (expected.map(str::to_owned).to_vec(), vec![0x17]));
}

#[test]
fn a_statement_that_is_old_is_prepared_again() {
    for number in [1243, 1615] {
        let mut session = open();
        run(&mut session, "a", 1);
        session.query("a", vec![]);
        session.take_output();
        assert!(events(&mut session, &packets(1, &[error(number)])).is_empty());
        assert_eq!(sent(&mut session), [(0, vec![0x19, 1, 0, 0, 0]), (0, b"\x16a".to_vec())]);
        events(&mut session, &packets(1, &prepared(2, 0, 0)));
        let got = events(&mut session, &packets(1, &[error(number)]));
        assert!(matches!(got.as_slice(), [Event::Failed(2, Failure::Server(_))]), "not twice");
        assert_eq!(commands(&mut session), [0x17, 0x19]);
    }
    let mut session = open();
    session.script("a");
    assert_eq!(events(&mut session, &packets(1, &[error(1615)])).len(), 1);
}

#[test]
fn a_connection_keeps_so_many_statements() {
    let mut session = open();
    for at in 0..=255 {
        run(&mut session, &at.to_string(), at);
    }
    session.query("0", vec![]);
    events(&mut session, &packets(1, &[ok(0, 0)]));
    session.query("new", vec![]);
    session.take_output();
    events(&mut session, &packets(1, &[vec![0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]]));
    let output = sent(&mut session);
    assert_eq!(
        (&output[0], output[1].1[0]),
        (&(0, vec![0x19, 1, 0, 0, 0]), 0x17),
        "the one that nobody used for the longest time"
    );
}

#[test]
fn the_state_of_the_transaction_is_known() {
    let mut session = open();
    session.script("begin");
    assert!(!session.is_in_transaction());
    events(&mut session, &packets(1, &[finish(0, 0, 0, 3)]));
    assert!(session.is_in_transaction());
}

#[test]
fn a_server_that_ends_or_answers_another_thing_ends_the_connection() {
    let Error::Server(reason) = fails(&mut open(), &packets(0, &[error(4031)])) else { panic!("another error") };
    assert_eq!(reason.number, 4031);
    assert_eq!(fails(&mut open(), &packets(9, &[ok(0, 0)])), Error::Malformed, "nobody asked");
    let running = || {
        let mut session = open();
        session.query("a", vec![]);
        events(&mut session, &packets(1, &prepared(1, 0, 1)));
        session
    };
    for wrong in [
        vec![vec![]],
        vec![vec![0xFB]],
        vec![vec![0]],
        vec![vec![1, 1]],
        vec![vec![0xFC, 0, 0]],
        vec![vec![1], vec![3]],
        vec![vec![1], id(), vec![1, 0, 0]],
        vec![vec![1], id(), vec![0, 0]],
        vec![vec![1], id(), [row(1), vec![0]].concat()],
        vec![vec![1], id(), vec![0xFE]],
        vec![vec![0xFF, 0]],
    ] {
        assert_eq!(fails(&mut running(), &packets(1, &wrong)), Error::Malformed, "{wrong:?}");
    }
    assert_eq!(fails(&mut running(), &packets(2, &[ok(0, 0)])), Error::Malformed, "a packet is lost");
    for wrong in [vec![1], vec![0, 1], end()] {
        let mut session = open();
        session.query("a", vec![]);
        assert_eq!(fails(&mut session, &packets(1, &[wrong])), Error::Malformed);
    }
    let mut session = open();
    session.query("a", vec![]);
    let mut other = column("a", 3, 63, 0);
    let length = other.len() - 13;
    other[length] = 11;
    assert_eq!(fails(&mut session, &packets(1, &[prepared(1, 0, 1)[0].clone(), other])), Error::Malformed);
}

#[test]
fn the_answers_come_in_pieces_of_any_length() {
    let answers = [packets(1, &prepared(1, 0, 1)), packets(1, &found(&[7]))];
    for piece in [1, 2, 3, 7] {
        let mut session = open();
        session.query("a", vec![]);
        let got: Vec<Event> = answers
            .iter()
            .flat_map(|bytes| bytes.chunks(piece))
            .flat_map(|bytes| events(&mut session, bytes))
            .collect();
        assert_eq!(ends(&got), ["started 1", "row 1", "done 1 1 None"]);
    }
}

#[test]
fn a_query_that_is_described_does_not_run() {
    const NOT_NULL: u8 = 1;
    let mut session = open();
    let one = session.describe("select a, b from t where a = ?");
    let next = session.describe("select 1");
    assert_eq!(commands(&mut session), [0x16]);
    let answer = [
        vec![vec![0, 1, 0, 0, 0, 2, 0, 1, 0, 0, 0, 0], column("?", kind::VAR_STRING, 63, 0)],
        vec![column("a", kind::TINY, 63, NOT_NULL), column("b", kind::STRING, 45, 0)],
    ];
    let got = events(&mut session, &packets(1, &answer.concat()));
    let [Event::Described(id, parameters, columns)] = got.as_slice() else { panic!("{got:?}") };
    assert_eq!((*id, *parameters), (one, 1));
    let seen: Vec<_> = columns.iter().map(|one| (one.name.as_str(), one.length, one.is_nullable)).collect();
    assert_eq!(seen, [("a", 256, false), ("b", 256, true)]);
    // The statement closes, and the next one goes.
    assert_eq!(commands(&mut session), [0x19, 0x16]);
    let got = events(&mut session, &packets(1, &prepared(2, 0, 0)));
    assert!(
        matches!(got.as_slice(), [Event::Described(id, 0, columns)] if *id == next && columns.is_empty()),
        "{got:?}"
    );
    assert_eq!(session.pending(), 0);
}
