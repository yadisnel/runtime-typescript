use crate::common::{BytePos, comments::Comment};

#[derive(Debug, Clone)]
pub struct BufferedComment {
    pub kind: BufferedCommentKind,
    pub pos: BytePos,
    pub comment: Comment,
}

#[derive(Debug, Clone, Copy)]
pub enum BufferedCommentKind {
    Leading,
    Trailing,
}

#[derive(Default, Clone)]
pub struct CommentsBuffer {
    comments: Vec<BufferedComment>,
    pending_leading: Vec<Comment>,
}

#[derive(Debug, Default)]
pub struct CommentsBufferCheckpoint {
    comments_pos: usize,
    pending_leading: usize,
}

impl CommentsBuffer {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn checkpoint_save(&self) -> CommentsBufferCheckpoint {
        CommentsBufferCheckpoint {
            comments_pos: self.comments.len(),
            pending_leading: self.pending_leading.len(),
        }
    }

    pub(crate) fn checkpoint_load(&mut self, checkpoint: CommentsBufferCheckpoint) {
        self.comments.truncate(checkpoint.comments_pos);
        self.pending_leading.truncate(checkpoint.pending_leading);
    }

    pub(crate) fn retain_before(&mut self, pos: BytePos) {
        self.comments
            .retain(|comment| comment.comment.span.lo < pos);
        self.pending_leading.retain(|comment| comment.span.lo < pos);
    }
}

impl CommentsBuffer {
    #[inline(always)]
    pub(crate) fn push_comment(&mut self, comment: BufferedComment) {
        self.comments.push(comment);
    }

    #[inline(always)]
    pub(crate) fn push_pending(&mut self, comment: Comment) {
        self.pending_leading.push(comment);
    }

    #[inline(always)]
    pub(crate) fn has_pending(&self) -> bool {
        !self.pending_leading.is_empty()
    }

    #[inline(always)]
    pub(crate) fn pending_to_comment(&mut self, kind: BufferedCommentKind, pos: BytePos) {
        // Most tokens have no pending comments; avoid creating an empty drain
        // on this lexer hot path.
        match self.pending_leading.len() {
            0 => return,
            1 => {
                let comment = self.pending_leading.pop().unwrap();
                let comment = BufferedComment { kind, pos, comment };
                self.comments.push(comment);
                return;
            }
            _ => {}
        }

        for comment in self.pending_leading.drain(..) {
            let comment = BufferedComment { kind, pos, comment };
            self.comments.push(comment);
        }
    }

    #[inline(always)]
    pub(crate) fn take_comments(&mut self) -> impl Iterator<Item = BufferedComment> + '_ {
        self.comments.drain(..)
    }
}
