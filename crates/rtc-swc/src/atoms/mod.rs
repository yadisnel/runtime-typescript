//! The interned strings of SWC (`swc_atoms` and `hstr` at `da79677`), rewritten without `unsafe` and without
//! `hstr`, `triomphe`, `once_cell` and `rustc-hash`: an [`Atom`] is a static string or a shared `Arc<str>`; a
//! [`Wtf8Atom`] is an [`Atom`] when its text is UTF-8 and its WTF-8 bytes when it holds a lone surrogate. The names,
//! the equality and the `Debug` text are those of the original, so a parse prints the same in both.

pub mod wtf8;

use std::borrow::{Borrow, Cow};
use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt::{self, Display, Formatter};
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::rc::Rc;
use std::sync::Arc;

pub use self::wtf8::{CodePoint, Wtf8Buf};

/// An immutable string, cheap to clone.
#[derive(Clone)]
pub struct Atom(Repr);

#[derive(Clone)]
enum Repr {
    Static(&'static str),
    Shared(Arc<str>),
}

impl Atom {
    /// An atom with the text of `s`.
    pub fn new<S: AsRef<str>>(s: S) -> Self {
        Atom(Repr::Shared(Arc::from(s.as_ref())))
    }

    /// An atom of a string literal, with no allocation (`atom!`).
    pub const fn from_static(s: &'static str) -> Self {
        Atom(Repr::Static(s))
    }

    /// The text with ASCII letters in lower case.
    pub fn to_ascii_lowercase(&self) -> Self {
        Atom::new(self.as_str().to_ascii_lowercase())
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        match &self.0 {
            Repr::Static(s) => s,
            Repr::Shared(s) => s,
        }
    }
}

impl Default for Atom {
    fn default() -> Self {
        Atom::from_static("")
    }
}

impl Deref for Atom {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq for Atom {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Atom {}

impl Hash for Atom {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl PartialOrd for Atom {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Atom {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl Borrow<str> for Atom {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for Atom {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Debug for Atom {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl Display for Atom {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(self.as_str(), f)
    }
}

impl PartialEq<str> for Atom {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<Atom> for str {
    fn eq(&self, other: &Atom) -> bool {
        self == other.as_str()
    }
}

macro_rules! impl_eq_from {
    ($($ty:ty),*) => {$(
        impl PartialEq<$ty> for Atom {
            fn eq(&self, other: &$ty) -> bool {
                self.as_str() == AsRef::<str>::as_ref(other)
            }
        }

        impl From<$ty> for Atom {
            fn from(s: $ty) -> Self {
                Atom::new(s)
            }
        }
    )*};
}

impl_eq_from!(&'_ str, Box<str>, String, Cow<'_, str>);

impl PartialEq<Arc<str>> for Atom {
    fn eq(&self, other: &Arc<str>) -> bool {
        self.as_str() == &**other
    }
}

impl PartialEq<Rc<str>> for Atom {
    fn eq(&self, other: &Rc<str>) -> bool {
        self.as_str() == &**other
    }
}

/// An [`Atom`] for a string literal.
#[macro_export]
macro_rules! atom {
    ($s:expr) => {
        $crate::atoms::Atom::from_static($s)
    };
}

/// A string that may hold lone surrogates: the value of a string literal.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Wtf8Atom(Wtf8Repr);

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Wtf8Repr {
    /// UTF-8 text.
    Text(Atom),
    /// WTF-8 bytes with at least one lone surrogate.
    Wtf8(Arc<[u8]>),
}

impl Wtf8Atom {
    /// A value with the text of `s`.
    pub fn new(s: impl Into<Wtf8Atom>) -> Self {
        s.into()
    }

    /// Whether the value is the empty string.
    pub fn is_empty(&self) -> bool {
        self.as_bytes().is_empty()
    }

    /// The WTF-8 bytes.
    pub fn as_bytes(&self) -> &[u8] {
        match &self.0 {
            Wtf8Repr::Text(a) => a.as_bytes(),
            Wtf8Repr::Wtf8(b) => b,
        }
    }

    /// The text, when it holds no lone surrogate.
    pub fn as_str(&self) -> Option<&str> {
        self.as_atom().map(Atom::as_str)
    }

    /// The [`Atom`], when the text holds no lone surrogate.
    pub fn as_atom(&self) -> Option<&Atom> {
        match &self.0 {
            Wtf8Repr::Text(a) => Some(a),
            Wtf8Repr::Wtf8(_) => None,
        }
    }

    /// The text with U+FFFD in place of each lone surrogate.
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        wtf8::to_string_lossy(self.as_bytes())
    }

    /// An [`Atom`] with U+FFFD in place of each lone surrogate.
    pub fn to_atom_lossy(&self) -> Cow<'_, Atom> {
        match &self.0 {
            Wtf8Repr::Text(a) => Cow::Borrowed(a),
            Wtf8Repr::Wtf8(b) => Cow::Owned(Atom::new(wtf8::to_string_lossy(b))),
        }
    }

    /// The [`Atom`], or the value back when it holds a lone surrogate.
    pub fn try_into_atom(self) -> Result<Atom, Wtf8Atom> {
        match self.0 {
            Wtf8Repr::Text(a) => Ok(a),
            other @ Wtf8Repr::Wtf8(_) => Err(Wtf8Atom(other)),
        }
    }

    /// A value from WTF-8 bytes this crate wrote.
    pub fn from_wtf8_bytes(bytes: &[u8]) -> Self {
        match std::str::from_utf8(bytes) {
            Ok(text) => Wtf8Atom(Wtf8Repr::Text(Atom::from(text))),
            Err(_) => Wtf8Atom(Wtf8Repr::Wtf8(Arc::from(bytes))),
        }
    }
}

impl Default for Wtf8Atom {
    fn default() -> Self {
        Wtf8Atom(Wtf8Repr::Text(Atom::default()))
    }
}

/// The `Debug` text of the original's `Wtf8`: the text between quotes, unescaped, with each lone surrogate as
/// `\u{XXXX}`.
impl fmt::Debug for Wtf8Atom {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        wtf8::debug(self.as_bytes(), f)
    }
}

impl From<Atom> for Wtf8Atom {
    fn from(a: Atom) -> Self {
        Wtf8Atom(Wtf8Repr::Text(a))
    }
}

impl From<&str> for Wtf8Atom {
    fn from(s: &str) -> Self {
        Wtf8Atom(Wtf8Repr::Text(Atom::from(s)))
    }
}

impl From<String> for Wtf8Atom {
    fn from(s: String) -> Self {
        Wtf8Atom(Wtf8Repr::Text(Atom::from(s)))
    }
}

impl From<Wtf8Buf> for Wtf8Atom {
    fn from(b: Wtf8Buf) -> Self {
        Wtf8Atom::from_wtf8_bytes(b.as_bytes())
    }
}

impl From<&Wtf8Buf> for Wtf8Atom {
    fn from(b: &Wtf8Buf) -> Self {
        Wtf8Atom::from_wtf8_bytes(b.as_bytes())
    }
}

impl PartialEq<str> for Wtf8Atom {
    fn eq(&self, other: &str) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl PartialEq<&str> for Wtf8Atom {
    fn eq(&self, other: &&str) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl PartialEq<Atom> for Wtf8Atom {
    fn eq(&self, other: &Atom) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

/// Keeps one copy of each text it is given.
#[derive(Debug, Default)]
pub struct AtomStore(HashSet<Arc<str>>);

impl AtomStore {
    /// The atom of `s`, shared with every earlier atom of the same text.
    pub fn atom<'a>(&mut self, s: impl Into<Cow<'a, str>>) -> Atom {
        let s = s.into();
        if let Some(kept) = self.0.get(&*s) {
            return Atom(Repr::Shared(kept.clone()));
        }
        let kept: Arc<str> = Arc::from(&*s);
        self.0.insert(kept.clone());
        Atom(Repr::Shared(kept))
    }

    /// The value of WTF-8 bytes, its text shared as [`AtomStore::atom`] does.
    pub fn wtf8_atom(&mut self, bytes: &[u8]) -> Wtf8Atom {
        match std::str::from_utf8(bytes) {
            Ok(text) => Wtf8Atom(Wtf8Repr::Text(self.atom(text))),
            Err(_) => Wtf8Atom(Wtf8Repr::Wtf8(Arc::from(bytes))),
        }
    }
}

/// An [`AtomStore`] shared by the lexer and the parser of one file.
#[derive(Debug, Default)]
pub struct AtomStoreCell(RefCell<AtomStore>);

impl AtomStoreCell {
    /// See [`AtomStore::atom`].
    pub fn atom<'a>(&self, s: impl Into<Cow<'a, str>>) -> Atom {
        self.0.borrow_mut().atom(s)
    }

    /// See [`AtomStore::wtf8_atom`].
    pub fn wtf8_atom(&self, bytes: &[u8]) -> Wtf8Atom {
        self.0.borrow_mut().wtf8_atom(bytes)
    }
}
