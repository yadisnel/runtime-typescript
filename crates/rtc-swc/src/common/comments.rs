//! Comments of the source, as `swc_common::comments` at `da79677` keeps them, with the part of its API the parser
//! calls: the lexer adds each comment as leading or trailing at a position, and the caller takes them all at the end.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::atoms::Atom;
use crate::common::{BytePos, Span};

/// Where the lexer puts the comments it reads.
///
/// Methods take `&self`: the TypeScript parser backtracks, so it shares the storage instead of cloning it.
pub trait Comments {
    /// Adds a comment that comes before the token at `pos`.
    fn add_leading(&self, pos: BytePos, cmt: Comment);

    /// Adds a comment that comes after the token that ends at `pos`.
    fn add_trailing(&self, pos: BytePos, cmt: Comment);
}

/// The comments at each position.
pub type SingleThreadedCommentsMapInner = HashMap<BytePos, Vec<Comment>>;
/// The comments at each position, shared.
pub type SingleThreadedCommentsMap = Rc<RefCell<SingleThreadedCommentsMapInner>>;

/// Single-threaded storage for comments.
#[derive(Debug, Clone, Default)]
pub struct SingleThreadedComments {
    leading: SingleThreadedCommentsMap,
    trailing: SingleThreadedCommentsMap,
}

impl Comments for SingleThreadedComments {
    fn add_leading(&self, pos: BytePos, cmt: Comment) {
        self.leading.borrow_mut().entry(pos).or_default().push(cmt);
    }

    fn add_trailing(&self, pos: BytePos, cmt: Comment) {
        self.trailing.borrow_mut().entry(pos).or_default().push(cmt);
    }
}

impl SingleThreadedComments {
    /// Takes all the comments as (leading, trailing).
    pub fn take_all(self) -> (SingleThreadedCommentsMap, SingleThreadedCommentsMap) {
        (self.leading, self.trailing)
    }
}

/// One comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    /// `//` or `/* */`.
    pub kind: CommentKind,
    /// Where it is, delimiters included.
    pub span: Span,
    /// The text between the delimiters.
    pub text: Atom,
}

/// The kind of a comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentKind {
    /// `// …`
    Line = 0,
    /// `/* … */`
    Block = 1,
}
