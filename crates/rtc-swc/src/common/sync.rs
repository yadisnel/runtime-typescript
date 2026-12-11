//! `swc_common::sync` without its concurrent variant: the parser runs on one thread per file.

/// A shared pointer.
pub type Lrc<T> = std::rc::Rc<T>;
