//! What the decoders of `rt:json` ask of a text that they read and found wrong: where each problem is, and
//! the text without the values that a repeated key takes the place of.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use rt_std_json::{Kind, Reader, State, SyntaxError, Writer};

/// The bytes of a pointer. A part that would make it longer is written as [`CUT`]: a text with a long key and many
/// values that are wrong inside would have the key once for each of them.
const MOST_BYTES: usize = 1024;
const CUT: &[u8] = "/…".as_bytes();

/// A part of a path: a key, or a place in an array.
enum Part {
    Key(Vec<u8>),
    Place(usize),
}

/// The JSON pointers (RFC 6901) of the values of `text` that have the marks `wanted` before them, each one with the end
/// that comes with it.
pub(crate) fn paths_of(text: &[u8], marks: &[u32], wanted: &[(usize, &[u8])]) -> Result<Vec<Vec<u8>>, SyntaxError> {
    let mut paths = vec![Vec::new(); wanted.len()];
    let mut order: Vec<usize> = (0..wanted.len()).collect();
    order.sort_by_key(|at| std::cmp::Reverse(wanted[*at].0));
    let mut state = State::default();
    let mut reader = Reader::over(text, marks, &mut state);
    let mut open: Vec<Part> = Vec::new();
    loop {
        while let Some(at) = order.pop_if(|at| wanted[*at].0 <= reader.place().0) {
            paths[at] = pointer(&open, wanted[at].1);
        }
        if order.is_empty() {
            return Ok(paths);
        }
        match reader.kind()? {
            Kind::Array => {
                reader.array()?;
                open.push(Part::Place(0));
            }
            Kind::Object => {
                reader.object()?;
                open.push(Part::Key(Vec::new()));
            }
            _ => {
                reader.skip()?;
                pass(&mut open);
            }
        }
        while !open.is_empty() && !reader.more()? {
            open.pop();
            pass(&mut open);
        }
        match open.last_mut() {
            Some(Part::Key(key)) => *key = reader.name()?.into_owned(),
            Some(Part::Place(_)) => {}
            None => return Ok(paths),
        }
    }
}

/// Notes that a value of the innermost container of `open` has ended.
fn pass(open: &mut [Part]) {
    if let Some(Part::Place(place)) = open.last_mut() {
        *place += 1;
    }
}

/// The pointer of the value inside `open`, with `end` after it.
fn pointer(open: &[Part], end: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for part in open {
        let room = MOST_BYTES.saturating_sub(out.len());
        // A long key is not even copied.
        let is_long = matches!(part, Part::Key(key) if key.len() >= room);
        let text = if is_long { CUT.to_vec() } else { written(part) };
        out.extend(if text.len() > room { CUT } else { &text });
    }
    out.extend(end);
    out
}

/// The text of `part` in a pointer.
fn written(part: &Part) -> Vec<u8> {
    let mut out = vec![b'/'];
    match part {
        Part::Place(place) => out.extend(place.to_string().into_bytes()),
        Part::Key(key) => {
            for byte in key {
                match byte {
                    b'~' => out.extend(b"~0"),
                    b'/' => out.extend(b"~1"),
                    _ => out.push(*byte),
                }
            }
        }
    }
    out
}

/// A value of a text.
enum Tree<'a> {
    /// One without parts, where it is written.
    Simple(Range<usize>),
    List(Vec<Tree<'a>>),
    Object(Entries<'a>),
}

/// The entries of an object in the order of their keys, with the place of each key.
#[derive(Default)]
struct Entries<'a> {
    list: Vec<(Cow<'a, [u8]>, Tree<'a>)>,
    places: HashMap<Cow<'a, [u8]>, usize>,
}

/// `text`, which is right, where each object has a key once, with the last of its values in the place of the first;
/// none when no key is repeated.
pub(crate) fn without_repeated(text: &[u8], marks: &[u32]) -> Result<Option<Vec<u8>>, SyntaxError> {
    let mut state = State::default();
    let mut reader = Reader::over(text, marks, &mut state);
    let mut is_repeated = false;
    let tree = tree_of(&mut reader, &mut is_repeated)?;
    if !is_repeated {
        return Ok(None);
    }
    let mut out = Writer::new(Vec::with_capacity(text.len()));
    write(text, &tree, &mut out);
    Ok(Some(out.finish()))
}

/// The next value of `reader`. It calls itself for each level, and the reader has a limit of them.
fn tree_of<'a>(reader: &mut Reader<'a, &'a mut State>, is_repeated: &mut bool) -> Result<Tree<'a>, SyntaxError> {
    match reader.kind()? {
        Kind::Array => {
            reader.array()?;
            let mut list = Vec::new();
            while reader.more()? {
                list.push(tree_of(reader, is_repeated)?);
            }
            Ok(Tree::List(list))
        }
        Kind::Object => {
            reader.object()?;
            let mut entries = Entries::default();
            while reader.more()? {
                let key = reader.name()?;
                let value = tree_of(reader, is_repeated)?;
                if let Some(place) = entries.places.get(&key) {
                    entries.list[*place].1 = value;
                    *is_repeated = true;
                } else {
                    entries.places.insert(key.clone(), entries.list.len());
                    entries.list.push((key, value));
                }
            }
            Ok(Tree::Object(entries))
        }
        _ => {
            let start = reader.position();
            let length = reader.raw()?.len();
            Ok(Tree::Simple(start..start + length))
        }
    }
}

fn write(text: &[u8], tree: &Tree<'_>, out: &mut Writer) {
    match tree {
        Tree::Simple(place) => out.raw(&text[place.clone()]),
        Tree::List(list) => {
            out.array();
            for value in list {
                write(text, value, out);
            }
            out.end_array();
        }
        Tree::Object(entries) => {
            out.object();
            for (key, value) in &entries.list {
                out.key(key);
                write(text, value, out);
            }
            out.end_object();
        }
    }
}
