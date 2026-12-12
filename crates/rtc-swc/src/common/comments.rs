use std::{
    cell::{Ref, RefCell},
    rc::Rc,
};

use std::collections::HashMap;

use crate::atoms::Atom;
use crate::common::{BytePos, DUMMY_SP, Span, Spanned};

/// The map type of the original, `rustc-hash`'s `FxHashMap`, here the standard one.
type FxHashMap<K, V> = HashMap<K, V>;

/// Stores comment.
///
/// ## Implementation notes
///
/// Methods uses `(&self)` instead of `(&mut self)` for some reasons. Firstly,
/// this is similar to the previous api. Secondly, typescript parser requires
/// backtracking, which requires [Clone]. To avoid cloning large vectors, we
/// must use [Rc<RefCell<Comments>>]. We have two option. We may implement it in
/// the parser or in the implementation. If we decide to go with first option,
/// we should pass [Comments] to parser, and as a result we need another method
/// to take comments back. If we decide to go with second way, we can just pass
/// [&Comments] to the parser. Thirdly, `(&self)` allows multi-threaded
/// use-cases such as swc itself.
///
/// We use [Option] instead of no-op Comments implementation to avoid allocation
/// unless required.
pub trait Comments {
    fn add_leading(&self, pos: BytePos, cmt: Comment);
    fn add_leading_comments(&self, pos: BytePos, comments: Vec<Comment>);
    fn has_leading(&self, pos: BytePos) -> bool;
    fn move_leading(&self, from: BytePos, to: BytePos);
    fn take_leading(&self, pos: BytePos) -> Option<Vec<Comment>>;
    fn get_leading(&self, pos: BytePos) -> Option<Vec<Comment>>;

    fn add_trailing(&self, pos: BytePos, cmt: Comment);
    fn add_trailing_comments(&self, pos: BytePos, comments: Vec<Comment>);
    fn has_trailing(&self, pos: BytePos) -> bool;
    fn move_trailing(&self, from: BytePos, to: BytePos);
    fn take_trailing(&self, pos: BytePos) -> Option<Vec<Comment>>;
    fn get_trailing(&self, pos: BytePos) -> Option<Vec<Comment>>;

    fn add_pure_comment(&self, pos: BytePos);

    /// This method is used to check if a comment with the given flag exist.
    ///
    /// If `flag` is `PURE`, this method will look for `@__PURE__` and
    /// `#__PURE__`.
    fn has_flag(&self, lo: BytePos, flag: &str) -> bool;
}

macro_rules! delegate {
    () => {
        fn add_leading(&self, pos: BytePos, cmt: Comment) {
            (**self).add_leading(pos, cmt)
        }

        fn add_leading_comments(&self, pos: BytePos, comments: Vec<Comment>) {
            (**self).add_leading_comments(pos, comments)
        }

        fn has_leading(&self, pos: BytePos) -> bool {
            (**self).has_leading(pos)
        }

        fn move_leading(&self, from: BytePos, to: BytePos) {
            (**self).move_leading(from, to)
        }

        fn take_leading(&self, pos: BytePos) -> Option<Vec<Comment>> {
            (**self).take_leading(pos)
        }

        fn get_leading(&self, pos: BytePos) -> Option<Vec<Comment>> {
            (**self).get_leading(pos)
        }

        fn add_trailing(&self, pos: BytePos, cmt: Comment) {
            (**self).add_trailing(pos, cmt)
        }

        fn add_trailing_comments(&self, pos: BytePos, comments: Vec<Comment>) {
            (**self).add_trailing_comments(pos, comments)
        }

        fn has_trailing(&self, pos: BytePos) -> bool {
            (**self).has_trailing(pos)
        }

        fn move_trailing(&self, from: BytePos, to: BytePos) {
            (**self).move_trailing(from, to)
        }

        fn take_trailing(&self, pos: BytePos) -> Option<Vec<Comment>> {
            (**self).take_trailing(pos)
        }

        fn get_trailing(&self, pos: BytePos) -> Option<Vec<Comment>> {
            (**self).get_trailing(pos)
        }

        fn add_pure_comment(&self, pos: BytePos) {
            (**self).add_pure_comment(pos)
        }

        fn has_flag(&self, lo: BytePos, flag: &str) -> bool {
            (**self).has_flag(lo, flag)
        }
    };
}

impl<T> Comments for &'_ T
where
    T: ?Sized + Comments,
{
    delegate!();
}

/// With [None], this implementation stores no comment and finds none.
impl<C> Comments for Option<C>
where
    C: Comments,
{
    fn add_leading(&self, pos: BytePos, cmt: Comment) {
        if let Some(c) = self {
            c.add_leading(pos, cmt)
        }
    }

    fn add_leading_comments(&self, pos: BytePos, comments: Vec<Comment>) {
        if let Some(c) = self {
            c.add_leading_comments(pos, comments)
        }
    }

    fn has_leading(&self, pos: BytePos) -> bool {
        if let Some(c) = self {
            c.has_leading(pos)
        } else {
            false
        }
    }

    fn move_leading(&self, from: BytePos, to: BytePos) {
        if let Some(c) = self {
            c.move_leading(from, to)
        }
    }

    fn take_leading(&self, pos: BytePos) -> Option<Vec<Comment>> {
        if let Some(c) = self {
            c.take_leading(pos)
        } else {
            None
        }
    }

    fn get_leading(&self, pos: BytePos) -> Option<Vec<Comment>> {
        if let Some(c) = self {
            c.get_leading(pos)
        } else {
            None
        }
    }

    fn add_trailing(&self, pos: BytePos, cmt: Comment) {
        if let Some(c) = self {
            c.add_trailing(pos, cmt)
        }
    }

    fn add_trailing_comments(&self, pos: BytePos, comments: Vec<Comment>) {
        if let Some(c) = self {
            c.add_trailing_comments(pos, comments)
        }
    }

    fn has_trailing(&self, pos: BytePos) -> bool {
        if let Some(c) = self {
            c.has_trailing(pos)
        } else {
            false
        }
    }

    fn move_trailing(&self, from: BytePos, to: BytePos) {
        if let Some(c) = self {
            c.move_trailing(from, to)
        }
    }

    fn take_trailing(&self, pos: BytePos) -> Option<Vec<Comment>> {
        if let Some(c) = self {
            c.take_trailing(pos)
        } else {
            None
        }
    }

    fn get_trailing(&self, pos: BytePos) -> Option<Vec<Comment>> {
        if let Some(c) = self {
            c.get_trailing(pos)
        } else {
            None
        }
    }

    fn add_pure_comment(&self, pos: BytePos) {
        assert_ne!(pos, BytePos(0), "cannot add pure comment to zero position");

        if let Some(c) = self {
            c.add_pure_comment(pos)
        }
    }

    #[inline]
    fn has_flag(&self, lo: BytePos, flag: &str) -> bool {
        if let Some(c) = self {
            c.has_flag(lo, flag)
        } else {
            false
        }
    }
}

pub type SingleThreadedCommentsMapInner = FxHashMap<BytePos, Vec<Comment>>;
pub type SingleThreadedCommentsMap = Rc<RefCell<SingleThreadedCommentsMapInner>>;

/// Single-threaded storage for comments.
#[derive(Debug, Clone, Default)]
pub struct SingleThreadedComments {
    leading: SingleThreadedCommentsMap,
    trailing: SingleThreadedCommentsMap,
}

/// Adds a comment to a position's list unless the list holds it already. rt: a speculative parse that goes back reads
/// the comments of the tokens it reads again, and SWC added them again, so one comment could be listed many times.
fn push_once(list: &mut Vec<Comment>, cmt: Comment) {
    if !list
        .iter()
        .any(|c| c.span == cmt.span && c.kind == cmt.kind && c.text == cmt.text)
    {
        list.push(cmt);
    }
}

impl Comments for SingleThreadedComments {
    fn add_leading(&self, pos: BytePos, cmt: Comment) {
        push_once(self.leading.borrow_mut().entry(pos).or_default(), cmt);
    }

    fn add_leading_comments(&self, pos: BytePos, comments: Vec<Comment>) {
        let mut map = self.leading.borrow_mut();
        let list = map.entry(pos).or_default();
        for cmt in comments {
            push_once(list, cmt);
        }
    }

    fn has_leading(&self, pos: BytePos) -> bool {
        if let Some(v) = self.leading.borrow().get(&pos) {
            !v.is_empty()
        } else {
            false
        }
    }

    fn move_leading(&self, from: BytePos, to: BytePos) {
        let cmt = self.take_leading(from);

        if let Some(mut cmt) = cmt {
            if from < to && self.has_leading(to) {
                cmt.extend(self.take_leading(to).unwrap());
            }

            self.add_leading_comments(to, cmt);
        }
    }

    fn take_leading(&self, pos: BytePos) -> Option<Vec<Comment>> {
        self.leading.borrow_mut().remove(&pos)
    }

    fn get_leading(&self, pos: BytePos) -> Option<Vec<Comment>> {
        self.leading.borrow().get(&pos).map(|c| c.to_owned())
    }

    fn add_trailing(&self, pos: BytePos, cmt: Comment) {
        push_once(self.trailing.borrow_mut().entry(pos).or_default(), cmt);
    }

    fn add_trailing_comments(&self, pos: BytePos, comments: Vec<Comment>) {
        let mut map = self.trailing.borrow_mut();
        let list = map.entry(pos).or_default();
        for cmt in comments {
            push_once(list, cmt);
        }
    }

    fn has_trailing(&self, pos: BytePos) -> bool {
        if let Some(v) = self.trailing.borrow().get(&pos) {
            !v.is_empty()
        } else {
            false
        }
    }

    fn move_trailing(&self, from: BytePos, to: BytePos) {
        let cmt = self.take_trailing(from);

        if let Some(mut cmt) = cmt {
            if from < to && self.has_trailing(to) {
                cmt.extend(self.take_trailing(to).unwrap());
            }

            self.add_trailing_comments(to, cmt);
        }
    }

    fn take_trailing(&self, pos: BytePos) -> Option<Vec<Comment>> {
        self.trailing.borrow_mut().remove(&pos)
    }

    fn get_trailing(&self, pos: BytePos) -> Option<Vec<Comment>> {
        self.trailing.borrow().get(&pos).map(|c| c.to_owned())
    }

    fn add_pure_comment(&self, pos: BytePos) {
        assert_ne!(pos, BytePos(0), "cannot add pure comment to zero position");

        let mut leading_map = self.leading.borrow_mut();
        let leading = leading_map.entry(pos).or_default();
        let pure_comment = Comment {
            kind: CommentKind::Block,
            span: DUMMY_SP,
            text: atom!("#__PURE__"),
        };

        if !leading.iter().any(|c| c.text == pure_comment.text) {
            leading.push(pure_comment);
        }
    }

    fn has_flag(&self, lo: BytePos, flag: &str) -> bool {
        self.with_leading(lo, |comments| {
            for c in comments {
                if c.kind == CommentKind::Block {
                    for line in c.text.lines() {
                        // jsdoc
                        let line = line.trim_start_matches(['*', ' ']);
                        let line = line.trim();

                        //
                        if line.len() == (flag.len() + 5)
                            && (line.starts_with("#__") || line.starts_with("@__"))
                            && line.ends_with("__")
                            && flag == &line[3..line.len() - 2]
                        {
                            return true;
                        }
                    }
                }
            }

            false
        })
    }
}

impl SingleThreadedComments {
    /// Takes all the comments as (leading, trailing).
    pub fn take_all(self) -> (SingleThreadedCommentsMap, SingleThreadedCommentsMap) {
        (self.leading, self.trailing)
    }

    /// Borrows all the comments as (leading, trailing).
    pub fn borrow_all(
        &self,
    ) -> (
        Ref<'_, SingleThreadedCommentsMapInner>,
        Ref<'_, SingleThreadedCommentsMapInner>,
    ) {
        (self.leading.borrow(), self.trailing.borrow())
    }

    pub(crate) fn with_leading<F, Ret>(&self, pos: BytePos, op: F) -> Ret
    where
        F: FnOnce(&[Comment]) -> Ret,
    {
        if let Some(comments) = self.leading.borrow().get(&pos) {
            op(comments)
        } else {
            op(&[])
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub kind: CommentKind,
    pub span: Span,
    /// [`Atom::new_bad`][] is perfectly fine for this value.
    pub text: Atom,
}

impl Spanned for Comment {
    fn span(&self) -> Span {
        self.span
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentKind {
    Line = 0,
    Block = 1,
}

#[cfg(test)]
mod tests {
    use super::{Comment, CommentKind, Comments, SingleThreadedComments};
    use crate::atoms::Atom;
    use crate::common::{BytePos, DUMMY_SP};

    fn block(text: &str) -> Comment {
        Comment {
            kind: CommentKind::Block,
            span: DUMMY_SP,
            text: Atom::new(text),
        }
    }

    fn line(text: &str) -> Comment {
        Comment {
            kind: CommentKind::Line,
            span: DUMMY_SP,
            text: Atom::new(text),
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
}
