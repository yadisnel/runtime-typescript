//! Uploads with a server that fails.

use std::sync::Arc;

use rt_std_storage::answer::Refusal;
use rt_std_storage::multipart::{Action, PART, State, Upload};

fn refusal(status: u16) -> Refusal {
    Refusal { status, code: String::new(), message: String::new() }
}

fn lengths(actions: &[Action]) -> Vec<(u32, usize)> {
    let length = |action: &Action| match action {
        Action::Part { number, body, .. } => (*number, body.len()),
        other => panic!("{other:?}"),
    };
    actions.iter().map(length).collect()
}

/// An upload in parts that has started.
fn started(size: Option<u64>) -> Upload {
    let mut upload = Upload::new(size);
    upload.write(&vec![7; PART + 1]);
    assert_eq!(upload.take_actions(), [Action::Create { wait: 0 }]);
    upload.created(Ok("id".into()));
    upload
}

#[test]
fn a_small_object_goes_whole() {
    for length in [0, 5, PART] {
        let mut upload = Upload::new(None);
        upload.write(&vec![1; length]);
        assert!(upload.take_actions().is_empty() && upload.wants_more() == (length < PART));
        upload.end();
        assert_eq!(upload.take_actions(), [Action::Put { body: vec![1; length].into(), wait: 0 }]);
        upload.end();
        upload.write(b"late");
        assert!(upload.take_actions().is_empty());
        upload.finished(Ok("tag".into()));
        assert_eq!(upload.state(), &State::Done("tag".into()));
        upload.finished(Err(refusal(500)));
        assert!(upload.take_actions().is_empty() && !upload.wants_more());
    }
}

#[test]
fn a_large_object_goes_in_parts_and_in_order() {
    let mut upload = started(None);
    assert_eq!(lengths(&upload.take_actions()), [(1, PART)]);
    assert!(upload.wants_more());
    upload.write(&vec![7; 5 * PART]);
    assert_eq!(lengths(&upload.take_actions()), [(2, PART), (3, PART), (4, PART)], "four at a time");
    assert!(!upload.wants_more());
    upload.uploaded(3, Ok("t3".into()));
    upload.uploaded(3, Ok("again".into()));
    assert_eq!(lengths(&upload.take_actions()), [(5, PART)]);
    upload.end();
    upload.uploaded(1, Ok("t1".into()));
    assert_eq!(lengths(&upload.take_actions()), [(6, PART)]);
    for number in [6, 5, 4] {
        upload.uploaded(number, Ok(format!("t{number}")));
    }
    assert_eq!(lengths(&upload.take_actions()), [(7, 1)], "the last one is short");
    upload.uploaded(7, Ok("t7".into()));
    assert!(upload.take_actions().is_empty(), "the second one is on its way");
    upload.uploaded(2, Ok("t2".into()));
    let parts = (1..=7).map(|number| (number, format!("t{number}"))).collect();
    assert_eq!(upload.take_actions(), [Action::Complete { upload: "id".into(), parts, wait: 0 }]);
    upload.finished(Ok("whole".into()));
    assert_eq!(upload.state(), &State::Done("whole".into()));
}

#[test]
fn an_object_that_ends_with_a_part_has_no_empty_one() {
    let mut upload = started(None);
    upload.write(&vec![7; PART - 1]);
    upload.end();
    assert_eq!(lengths(&upload.take_actions()), [(1, PART), (2, PART)]);
    upload.uploaded(1, Ok("a".into()));
    upload.uploaded(2, Ok("b".into()));
    assert!(matches!(upload.take_actions().as_slice(), [Action::Complete { parts, .. }] if parts.len() == 2));
}

#[test]
fn a_known_length_decides_that_of_the_parts() {
    let terabyte = 1u64 << 40;
    let mut upload = started(Some(terabyte));
    assert!(upload.take_actions().is_empty() && upload.wants_more());
    let part = usize::try_from(terabyte.div_ceil(10_000)).expect("a length");
    upload.write(&vec![7; part]);
    assert_eq!(lengths(&upload.take_actions()), [(1, part)]);
}

#[test]
fn a_part_that_fails_goes_again_after_a_wait() {
    let mut upload = started(None);
    upload.take_actions();
    for expected in [200, 400, 800] {
        upload.uploaded(1, Err(refusal(503)));
        assert!(
            matches!(upload.take_actions().as_slice(), [Action::Part { number: 1, wait, body, .. }] if *wait == expected && body.len() == PART)
        );
    }
    upload.uploaded(1, Err(refusal(503)));
    assert_eq!(upload.take_actions(), [Action::Abort { upload: "id".into() }]);
    assert_eq!(upload.state(), &State::Failed(refusal(503)));
    upload.uploaded(1, Ok("late".into()));
    upload.write(b"late");
    upload.cancel(refusal(1));
    assert!(upload.take_actions().is_empty() && !upload.wants_more());
    assert_eq!(upload.state(), &State::Failed(refusal(503)));
    let mut upload = started(None);
    upload.uploaded(1, Err(refusal(403)));
    assert_eq!(upload.take_actions(), [Action::Abort { upload: "id".into() }], "a refusal does not go again");
}

#[test]
fn a_part_has_its_bytes_once_in_memory() {
    let mut upload = started(None);
    let sent = |upload: &mut Upload| match upload.take_actions().remove(0) {
        Action::Part { body, .. } => body,
        other => panic!("{other:?}"),
    };
    let first = sent(&mut upload);
    upload.uploaded(1, Err(refusal(503)));
    let again = sent(&mut upload);
    assert!(Arc::ptr_eq(&first, &again));
    upload.uploaded(1, Ok("tag".into()));
    assert_eq!(Arc::strong_count(&first), 2, "the upload keeps no part that arrived");
}

#[test]
fn the_start_and_the_end_go_again_too() {
    let mut upload = Upload::new(None);
    upload.write(&vec![7; PART + 1]);
    upload.created(Err(refusal(500)));
    assert_eq!(upload.take_actions(), [Action::Create { wait: 0 }, Action::Create { wait: 200 }]);
    upload.created(Ok("id".into()));
    upload.created(Ok("other".into()));
    upload.created(Err(refusal(500)));
    upload.finished(Err(refusal(500)));
    upload.finished(Ok("early".into()));
    upload.end();
    assert_eq!(upload.state(), &State::Open);
    assert_eq!(lengths(&upload.take_actions()), [(1, PART), (2, 1)]);
    upload.uploaded(1, Ok("a".into()));
    upload.uploaded(2, Ok("b".into()));
    for expected in [0, 200, 400, 800] {
        assert!(matches!(upload.take_actions().as_slice(), [Action::Complete { wait, .. }] if *wait == expected));
        upload.finished(Err(refusal(500)));
    }
    assert_eq!(upload.take_actions(), [Action::Abort { upload: "id".into() }]);
    let mut upload = Upload::new(None);
    upload.end();
    upload.take_actions();
    upload.finished(Err(refusal(403)));
    assert!(upload.take_actions().is_empty(), "nothing is left in the server");
    assert_eq!(upload.state(), &State::Failed(refusal(403)));
}

#[test]
fn an_upload_that_stops_leaves_nothing() {
    let mut upload = started(None);
    upload.cancel(refusal(0));
    assert_eq!(upload.take_actions(), [Action::Abort { upload: "id".into() }], "its parts do not go");
    let mut upload = Upload::new(None);
    upload.write(&vec![7; PART + 1]);
    upload.cancel(refusal(0));
    assert!(upload.take_actions().is_empty());
    upload.created(Ok("late".into()));
    assert_eq!(upload.take_actions(), [Action::Abort { upload: "late".into() }]);
}
