//! Template literal types with parts that are not known texts: `` `id-${string}` `` takes the texts that
//! begin with `id-`, and `` `${infer A}:${infer B}` `` takes one apart.

use crate::binder::Checker;
use crate::intern::{Interner, Type, TypeId, well_known};
use crate::known_utilities::recased;
use crate::relate::Relations;
use crate::shown_texts::in_template;

/// The most texts a template literal type is expanded to; past it, the type is too complex (TS2590).
const MAX_TEXTS: usize = 100_000;

/// The utility types that change the case of a text.
const RECASING: [&str; 4] = ["Capitalize", "Lowercase", "Uncapitalize", "Uppercase"];

/// The texts a template literal type writes and the types of the parts between them.
type Pieces = (Vec<String>, Vec<TypeId>);

impl Interner {
    /// The type of the texts with one of the types `parts` between each two of `texts`: a literal for each when all of
    /// them are known, and `string` when nothing is. None when they are too many.
    pub(crate) fn text_template(&mut self, texts: &[String], parts: &[TypeId]) -> Option<TypeId> {
        let mut made: Vec<Pieces> = vec![(vec![texts.first().cloned().unwrap_or_default()], Vec::new())];
        for (part, after) in parts.iter().zip(texts.iter().skip(1)) {
            let members = self.text_members(*part);
            if made.len() * members.len() > MAX_TEXTS {
                return None;
            }
            made = made.iter().flat_map(|made| members.iter().map(move |member| joined(made, member, after))).collect();
        }
        let types: Vec<TypeId> = made.into_iter().map(|pieces| self.of_pieces(pieces)).collect();
        Some(self.union_in_order(&types))
    }

    /// The template literal type with what `map` gives its parts.
    pub(crate) fn substitute_template(&mut self, texts: &[String], parts: &[TypeId], map: &[(u32, TypeId)]) -> TypeId {
        let parts: Vec<TypeId> = parts.iter().map(|part| self.substitute(*part, map)).collect();
        self.text_template(texts, &parts).unwrap_or(well_known::STRING)
    }

    /// What each member of `part` writes inside a template; nothing for `never`.
    fn text_members(&self, part: TypeId) -> Vec<Pieces> {
        let text = |text: &str| (vec![text.to_owned()], Vec::new());
        let mut written = Vec::new();
        for member in self.members_in_order(part) {
            match self.get(member) {
                Type::Never => {}
                Type::Boolean => written.extend([text("false"), text("true")]),
                Type::Undefined => written.push(text("undefined")),
                Type::Null => written.push(text("null")),
                Type::Template { texts, parts } => written.push((texts.clone(), parts.clone())),
                _ => written.push(match self.literal_text(member) {
                    Some(known) => text(&known),
                    None => (vec![String::new(), String::new()], vec![member]),
                }),
            }
        }
        written
    }

    fn of_pieces(&mut self, (texts, parts): Pieces) -> TypeId {
        if parts.is_empty() {
            return self.intern(Type::StringLiteral(texts.concat()));
        }
        // `${string}` alone is any text.
        let is_any_text = texts.iter().all(String::is_empty) && parts.iter().all(|part| *part == well_known::STRING);
        if is_any_text || !parts.iter().all(|part| self.is_template_part(*part)) {
            return well_known::STRING;
        }
        self.intern(Type::Template { texts, parts })
    }

    /// Whether a template literal type keeps a part of type `part`: a primitive, or what a type parameter gives.
    fn is_template_part(&self, part: TypeId) -> bool {
        matches!(self.get(part), Type::Error | Type::String | Type::Number | Type::Native(_) | Type::BigInt)
            || self.recased_text(part).is_some()
            || self.waits(part)
    }

    /// The utility type that writes any text its way, when `part` is one of them over `string`: `Uppercase<string>`.
    pub(crate) fn recased_text(&self, part: TypeId) -> Option<&str> {
        match self.get(part) {
            Type::Utility { name, args } if RECASING.contains(&&**name) && args == &[well_known::STRING] => Some(name),
            _ => None,
        }
    }

    /// `ty`, `string` or a template literal type, as the utility type `name` writes its texts.
    pub(crate) fn recased_template(&mut self, name: &str, ty: TypeId) -> TypeId {
        let (mut texts, mut parts) = match self.get(ty).clone() {
            Type::Template { texts, parts } => (texts, parts),
            _ => (vec![String::new(), String::new()], vec![ty]),
        };
        // `Capitalize` and `Uncapitalize` change the first character alone.
        let first_only = matches!(name, "Capitalize" | "Uncapitalize");
        let in_text = texts.first().is_some_and(|text| !text.is_empty());
        for text in texts.iter_mut().take(if first_only { 1 } else { usize::MAX }) {
            *text = recased(name, text);
        }
        let changed = match (first_only, in_text) {
            (true, true) => 0,
            (true, false) => 1,
            (false, _) => parts.len(),
        };
        for part in parts.iter_mut().take(changed) {
            if *part == well_known::STRING || self.waits(*part) || (!first_only && self.recased_text(*part).is_some()) {
                let of = if self.waits(*part) { *part } else { well_known::STRING };
                *part = self.intern(Type::Utility { name: name.to_owned(), args: vec![of] });
            }
        }
        self.of_pieces((texts, parts))
    }

    /// How a template literal type is written.
    pub(crate) fn display_template(&self, texts: &[String], parts: &[TypeId]) -> String {
        if let ([part], true) = (parts, texts.concat().is_empty())
            && self.recased_text(*part).is_some()
        {
            return self.display(*part);
        }
        let mut shown = texts.first().map(|text| in_template(text)).unwrap_or_default();
        for (part, after) in parts.iter().zip(texts.iter().skip(1)) {
            shown = format!("{shown}${{{}}}{}", self.display(*part), in_template(after));
        }
        format!("`{shown}`")
    }

    /// Whether the literal `text` is one of the texts of the template literal type `template`, whose parts do not wait.
    pub(crate) fn text_fits(&mut self, text: TypeId, template: TypeId) -> bool {
        let Type::Template { parts, .. } = self.get(template).clone() else { return false };
        self.template_parts(text, template).is_some_and(|found| {
            found.into_iter().zip(parts).all(|(found, part)| self.known_text_fits(found, part) == Some(true))
        })
    }

    /// Whether what a template takes in a text, `found`, is a text of its part `part`; none when only the relation of
    /// the two tells.
    fn known_text_fits(&self, found: TypeId, part: TypeId) -> Option<bool> {
        let Type::StringLiteral(text) = self.get(found) else { return None };
        if let Some(name) = self.recased_text(part) {
            return Some(recased(name, text) == *text);
        }
        match self.get(part) {
            Type::String => Some(true),
            Type::Number | Type::Native(_) => Some(is_number(text)),
            Type::BigInt => {
                let digits = text.strip_prefix('-').unwrap_or(text);
                Some(!digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit()))
            }
            _ => None,
        }
    }

    /// What `source`, a literal or a template literal type, has at each part of the template literal type `target`; none
    /// when its texts are not in it. A part with no text after it takes one character.
    pub(crate) fn template_parts(&mut self, source: TypeId, target: TypeId) -> Option<Vec<TypeId>> {
        let Type::Template { texts: wanted, .. } = self.get(target).clone() else { return None };
        let (texts, parts) = match self.get(source).clone() {
            Type::StringLiteral(text) => (vec![text], Vec::new()),
            Type::Template { texts, parts } => (texts, parts),
            _ => return None,
        };
        let mut reader = Reader::new(&texts, parts, &wanted)?;
        let mut found = Vec::new();
        for text in &wanted[1..wanted.len() - 1] {
            let end = if text.is_empty() { reader.next_character()? } else { reader.find(text)? };
            found.push(reader.take(end));
            reader.at += text.len();
        }
        let last = reader.texts.len() - 1;
        found.push(reader.take((last, reader.texts[last].len())));
        Some(found.into_iter().map(|pieces| self.of_pieces(pieces)).collect())
    }
}

/// A template literal type with `member` and then the text `after` added.
fn joined((texts, parts): &Pieces, (more, inside): &Pieces, after: &str) -> Pieces {
    let mut texts = texts.clone();
    if let (Some(last), Some((first, others))) = (texts.last_mut(), more.split_first()) {
        last.push_str(first);
        texts.extend(others.iter().cloned());
    }
    if let Some(last) = texts.last_mut() {
        last.push_str(after);
    }
    (texts, [parts.as_slice(), inside.as_slice()].concat())
}

/// Whether a text is one that a number is written with.
fn is_number(text: &str) -> bool {
    !text.is_empty() && text.trim() == text && rt_jsnum::number::parse(text).is_finite()
}

/// Reads the pieces of a template literal type from the start to the end.
struct Reader {
    texts: Vec<String>,
    parts: Vec<TypeId>,
    /// The text read now, and the byte of it that comes next.
    text: usize,
    at: usize,
}

impl Reader {
    /// The pieces between the first and the last of the texts `wanted`; none when they do not begin and end so.
    fn new(texts: &[String], parts: Vec<TypeId>, wanted: &[String]) -> Option<Self> {
        let (start, end) = (wanted.first()?, wanted.last()?);
        let is_short = texts.len() == 1 && texts[0].len() < start.len() + end.len();
        if is_short || !texts.first()?.starts_with(start.as_str()) {
            return None;
        }
        let (last, others) = texts.split_last()?;
        let kept = last.strip_suffix(end.as_str())?.to_owned();
        let texts = others.iter().cloned().chain([kept]).collect();
        Some(Self { texts, parts, text: 0, at: start.len() })
    }

    /// Where `text` comes next.
    fn find(&self, text: &str) -> Option<(usize, usize)> {
        let here = self.texts[self.text][self.at..].find(text).map(|found| (self.text, self.at + found));
        here.or_else(|| {
            let after = self.texts.iter().enumerate().skip(self.text + 1);
            after.into_iter().find_map(|(index, piece)| piece.find(text).map(|found| (index, found)))
        })
    }

    /// Where the next character ends, or the next part does.
    fn next_character(&self) -> Option<(usize, usize)> {
        match self.texts[self.text][self.at..].chars().next() {
            Some(character) => Some((self.text, self.at + character.len_utf8())),
            None => (self.text + 1 < self.texts.len()).then_some((self.text + 1, 0)),
        }
    }

    /// The pieces up to `end`, which are read.
    fn take(&mut self, (text, at): (usize, usize)) -> Pieces {
        let from = std::mem::replace(&mut self.at, at);
        let first = std::mem::replace(&mut self.text, text);
        if first == text {
            return (vec![self.texts[text][from..at].to_owned()], Vec::new());
        }
        let mut texts = vec![self.texts[first][from..].to_owned()];
        texts.extend_from_slice(&self.texts[first + 1..text]);
        texts.push(self.texts[text][..at].to_owned());
        (texts, self.parts[first..text].to_vec())
    }
}

impl Relations {
    /// Whether every text of `source`, a literal or a template literal type, is one of the template literal type
    /// `target`.
    pub(crate) fn template_fits(&mut self, types: &mut Interner, source: TypeId, target: TypeId) -> bool {
        let Type::Template { parts, .. } = types.get(target).clone() else { return false };
        let Some(found) = types.template_parts(source, target) else { return false };
        found.into_iter().zip(parts).all(|(found, part)| {
            types.known_text_fits(found, part).unwrap_or_else(|| {
                // A part alone is what it holds, and not only its text.
                let alone = match types.get(found) {
                    Type::Template { texts, parts } if parts.len() == 1 && texts.concat().is_empty() => parts[0],
                    _ => found,
                };
                self.assignable(types, alone, part)
            })
        })
    }
}

/// The literal types whose values are written as `text`, a number before a `bigint`.
fn values_written(text: &str) -> Vec<Type> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let is_whole = digits.bytes().all(|digit| digit.is_ascii_digit());
    let number = rt_jsnum::number::parse(text);
    let mut values = Vec::new();
    match text {
        "true" => values.push(Type::BooleanLiteral(true)),
        "false" => values.push(Type::BooleanLiteral(false)),
        "null" => values.push(Type::Null),
        "undefined" => values.push(Type::Undefined),
        _ => {
            if number.is_finite() && crate::enum_constants::number_text(number) == text {
                values.push(Type::NumberLiteral(number.to_bits()));
            }
            if is_whole && (text == "0" || !digits.is_empty() && !digits.starts_with('0')) {
                values.push(Type::BigIntLiteral(text.to_owned()));
            }
        }
    }
    values
}

impl Checker {
    /// Infers from `source`, a literal or a template literal type, what the parts of `target` are.
    pub(crate) fn infer_template(
        &mut self,
        (target, parts): (TypeId, &[TypeId]),
        source: TypeId,
        params: &[u32],
        map: &mut Vec<(u32, TypeId)>,
    ) {
        for (found, part) in self.types.template_parts(source, target).unwrap_or_default().into_iter().zip(parts) {
            let found = self.read_text_as(found, *part);
            self.infer(*part, found, params, map);
        }
    }

    /// The text `found` as what the constraint of the type parameter `part` asks when it takes no texts: a number, a
    /// `bigint`, a truth value, `null` or `undefined`.
    fn read_text_as(&mut self, found: TypeId, part: TypeId) -> TypeId {
        let (Type::StringLiteral(text), Type::Param(param)) = (self.types.get(found).clone(), self.types.get(part))
        else {
            return found;
        };
        let Some(constraint) = self.types.constraint(*param) else { return found };
        if self.assignable(found, constraint) {
            return found;
        }
        for read in values_written(&text) {
            let read = self.types.intern(read);
            if self.assignable(read, constraint) {
                return read;
            }
        }
        found
    }
}
