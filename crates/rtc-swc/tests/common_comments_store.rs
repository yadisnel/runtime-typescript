//! The comment store: leading and trailing comments by position, added once.

use rtc_swc::atoms::Atom;
use rtc_swc::common::comments::{Comment, CommentKind, Comments, SingleThreadedComments};
use rtc_swc::common::{BytePos, DUMMY_SP};

fn block(text: &str) -> Comment {
    Comment {
        kind: CommentKind::Block,
        span: DUMMY_SP,
        text: Atom::from(text),
    }
}

fn line(text: &str) -> Comment {
    Comment {
        kind: CommentKind::Line,
        span: DUMMY_SP,
        text: Atom::from(text),
    }
}

/// Every method on a store that starts empty, through whatever wraps it.
fn exercise(c: &dyn Comments) {
    let (a, b) = (BytePos(1), BytePos(2));
    assert!(!c.has_leading(a) && !c.has_trailing(a));
    c.add_leading(a, line(" one"));
    c.add_leading_comments(a, vec![block("* @__PURE__ "), block("x")]);
    assert!(c.has_leading(a));
    assert_eq!(c.get_leading(a).map(|v| v.len()), Some(3));
    c.move_leading(a, b);
    assert!(!c.has_leading(a) && c.has_leading(b));
    assert!(c.has_flag(b, "PURE"), "a jsdoc line with the flag");
    assert!(!c.has_flag(b, "OTHER"));
    c.add_leading(a, block("@__NO_SIDE_EFFECTS__"));
    assert_eq!(c.take_leading(a).map(|v| v.len()), Some(1));
    assert_eq!(c.take_leading(a), None);
    c.add_trailing(a, line(" two"));
    c.add_trailing_comments(a, vec![block("three")]);
    assert!(c.has_trailing(a));
    c.move_trailing(a, b);
    assert_eq!(c.get_trailing(b).map(|v| v.len()), Some(2));
    assert_eq!(c.take_trailing(b).map(|v| v.len()), Some(2));
    assert!(!c.has_trailing(b));
    c.add_pure_comment(BytePos(9));
    c.add_pure_comment(BytePos(9));
    assert_eq!(
        c.get_leading(BytePos(9)).map(|v| v.len()),
        Some(1),
        "one pure comment per place"
    );
    assert!(c.has_flag(BytePos(9), "PURE"));
}

#[test]
fn every_method_works_directly_by_reference_and_through_some() {
    exercise(&SingleThreadedComments::default());
    exercise(&&SingleThreadedComments::default());
    exercise(&Some(SingleThreadedComments::default()));
}

#[test]
fn a_comment_read_again_is_kept_once() {
    // A speculative parse that goes back reads the comments of its tokens again.
    let c = SingleThreadedComments::default();
    let (a, b) = (BytePos(1), BytePos(2));
    c.add_leading(a, line(" one"));
    c.add_leading(a, line(" one"));
    c.add_leading_comments(a, vec![block("two"), line(" one"), block("two")]);
    assert_eq!(c.get_leading(a).map(|v| v.len()), Some(2));
    c.add_trailing(b, line(" three"));
    c.add_trailing_comments(b, vec![line(" three"), line(" four")]);
    assert_eq!(c.get_trailing(b).map(|v| v.len()), Some(2));
    c.add_leading(b, line(" one"));
    c.move_leading(a, b);
    assert_eq!(
        c.get_leading(b).map(|v| v.len()),
        Some(2),
        "moving merges without repeating"
    );
}

#[test]
fn none_stores_nothing_and_finds_nothing() {
    let none: Option<SingleThreadedComments> = None;
    let a = BytePos(1);
    none.add_leading(a, line("x"));
    none.add_leading_comments(a, vec![line("x")]);
    none.add_trailing(a, line("x"));
    none.add_trailing_comments(a, vec![line("x")]);
    none.move_leading(a, BytePos(2));
    none.move_trailing(a, BytePos(2));
    none.add_pure_comment(a);
    assert!(!none.has_leading(a) && !none.has_trailing(a) && !none.has_flag(a, "PURE"));
    assert_eq!(
        (
            none.get_leading(a),
            none.get_trailing(a),
            none.take_leading(a),
            none.take_trailing(a)
        ),
        (None, None, None, None)
    );
}

#[test]
fn a_flag_is_a_block_comment_line_that_is_the_flag_between_its_markers() {
    let cases = [
        (block("@__PURE__"), true),
        (block("* #__PURE__ "), true),
        (block("first\n * @__PURE__\n"), true),
        (line("@__PURE__"), false),
        (block("@__PURE__ x"), false),
        (block("@@_PURE__"), false),
        (block("@__PURE_x"), false),
        (block("#__NOPE__"), false),
    ];
    for (index, (comment, flagged)) in cases.into_iter().enumerate() {
        let store = SingleThreadedComments::default();
        let pos = BytePos(u32::try_from(index).expect("a few cases") + 1);
        store.add_leading(pos, comment.clone());
        assert_eq!(store.has_flag(pos, "PURE"), flagged, "{:?}", comment.text);
    }
}
