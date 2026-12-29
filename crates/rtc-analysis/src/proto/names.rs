//! What the names of a `.proto` file are, and the rules that ask about the whole of a message or of an enum.

use std::collections::{BTreeMap, BTreeSet};

use super::read::{File, Name, Reserved, Written, WrittenEnum, WrittenField, WrittenMessage};
use super::{Enum, Error, Field, Kind, Label, Message, Schema};

/// The messages and the enums by their whole names, and the packages, which are none of them.
type Types = BTreeMap<String, Option<Kind>>;

/// The schema of a file, with the messages and the enums that its fields name.
pub(super) fn resolved(file: File) -> Result<Schema, Error> {
    let mut whole: Vec<String> = Vec::with_capacity(file.messages.len());
    for message in &file.messages {
        whole.push(joined(scope_of(message.outer, &whole, &file.package), &message.name.text));
    }
    let of_enum = |found: &WrittenEnum| joined(scope_of(found.outer, &whole, &file.package), &found.name.text);
    let enums: Vec<String> = file.enums.iter().map(of_enum).collect();
    only_once(&file, &whole)?;
    let mut types = Types::new();
    for (at, _) in file.package.match_indices('.').chain([(file.package.len(), "")]) {
        types.insert(file.package[..at].to_owned(), None);
    }
    types.extend(whole.iter().enumerate().map(|(at, name)| (name.clone(), Some(Kind::Message(at)))));
    types.extend(enums.iter().enumerate().map(|(at, name)| (name.clone(), Some(Kind::Enum(at)))));
    let messages = file.messages.into_iter().zip(whole).map(|(message, name)| of_message(message, name, &types));
    let messages = messages.collect::<Result<_, _>>()?;
    let enums = file.enums.into_iter().zip(enums).map(|(found, name)| of_values(found, name));
    Ok(Schema { messages, enums: enums.collect::<Result<_, _>>()? })
}

/// The whole name of what is around a declaration.
fn scope_of<'n>(outer: Option<usize>, whole: &'n [String], package: &'n str) -> &'n str {
    outer.map_or(package, |outer| &whole[outer])
}

fn joined(scope: &str, name: &str) -> String {
    if scope.is_empty() { name.to_owned() } else { format!("{scope}.{name}") }
}

/// Checks that nothing in a message, or in the file, has the name of something else there. The values of an enum are
/// beside it, not inside.
fn only_once(file: &File, whole: &[String]) -> Result<(), Error> {
    let mut names: Vec<(Option<usize>, &Name)> = Vec::new();
    for (at, message) in file.messages.iter().enumerate() {
        names.push((message.outer, &message.name));
        names.extend(message.fields.iter().map(|field| (Some(at), &field.name)));
        names.extend(message.one_ofs.iter().map(|name| (Some(at), name)));
    }
    for found in &file.enums {
        names.push((found.outer, &found.name));
        names.extend(found.values.iter().map(|(name, ..)| (found.outer, name)));
    }
    names.sort_by_key(|(_, name)| name.at);
    let mut seen = BTreeSet::new();
    for (outer, name) in names {
        if !seen.insert(joined(scope_of(outer, whole, &file.package), &name.text)) {
            return Err(Error::new(name.at, format!("there is another `{}` here", name.text)));
        }
    }
    Ok(())
}

fn of_message(message: WrittenMessage, name: String, types: &Types) -> Result<Message, Error> {
    let mut numbers: BTreeMap<u32, String> = BTreeMap::new();
    let mut in_json: BTreeMap<String, String> = BTreeMap::new();
    let mut fields = Vec::with_capacity(message.fields.len());
    for field in message.fields {
        let (number, at) = field.number;
        not_reserved(&message.reserved, &field.name, (i64::from(number), at))?;
        if let Some(other) = numbers.insert(number, field.name.text.clone()) {
            return Err(Error::new(at, format!("the number {number} is the one of `{other}` too")));
        }
        let place = field.name.at;
        let field = of_field(field, &name, types)?;
        if let Some(other) = in_json.insert(field.json_name.clone(), field.name.clone()) {
            let message = format!("`{}` and `{other}` have the same name in JSON", field.name);
            return Err(Error::new(place, message));
        }
        fields.push(field);
    }
    let one_ofs = message.one_ofs.into_iter().map(|name| name.text).collect();
    Ok(Message { name, fields, one_ofs })
}

fn of_field(field: WrittenField, scope: &str, types: &Types) -> Result<Field, Error> {
    let kind = match field.kind {
        Written::Known(kind) => kind,
        Written::Named(name) => found(&name, scope, types)?,
    };
    if let Some((_, at)) = field.packed
        && !(kind.is_packable() && field.key.is_none() && matches!(field.label, Label::Repeated { .. }))
    {
        return Err(Error::new(at, "only numbers and booleans can be packed"));
    }
    let label = match field.label {
        Label::Repeated { .. } => {
            Label::Repeated { packed: field.packed.map_or(kind.is_packable(), |(packed, _)| packed) }
        }
        label => label,
    };
    let kind = match field.key {
        Some(key) => Kind::Map(Box::new(key), Box::new(kind)),
        None => kind,
    };
    let json_name = field.json_name.unwrap_or_else(|| in_json(&field.name.text));
    Ok(Field { name: field.name.text, json_name, number: field.number.0, label, kind })
}

/// The type that `name` names in `scope`: the first part of the name is looked for from the innermost scope out, and the
/// rest is inside what it is.
fn found(name: &Name, scope: &str, types: &Types) -> Result<Kind, Error> {
    let missing = || Error::new(name.at, format!("there is no type `{}`", name.text));
    if let Some(whole) = name.text.strip_prefix('.') {
        return types.get(whole).cloned().flatten().ok_or_else(missing);
    }
    let first = name.text.split('.').next().unwrap_or_default();
    let mut scope = scope;
    loop {
        if types.contains_key(&joined(scope, first)) {
            return types.get(&joined(scope, &name.text)).cloned().flatten().ok_or_else(missing);
        }
        if scope.is_empty() {
            return Err(missing());
        }
        scope = scope.rfind('.').map_or("", |end| &scope[..end]);
    }
}

fn of_values(found: WrittenEnum, name: String) -> Result<Enum, Error> {
    match found.values.first() {
        None => return Err(Error::new(found.name.at, "an enum has at least one value")),
        Some((_, 0, _)) => {}
        Some((.., at)) => return Err(Error::new(*at, "the first value of an enum is 0")),
    }
    let mut numbers: BTreeMap<i32, String> = BTreeMap::new();
    for (value, number, at) in &found.values {
        not_reserved(&found.reserved, value, (i64::from(*number), *at))?;
        if let Some(other) = numbers.insert(*number, value.text.clone())
            && !found.is_alias_allowed
        {
            return Err(Error::new(*at, format!("the number {number} is the one of `{other}` too")));
        }
    }
    Ok(Enum { name, values: found.values.into_iter().map(|(name, number, _)| (name.text, number)).collect() })
}

fn not_reserved(reserved: &Reserved, name: &Name, (number, at): (i64, usize)) -> Result<(), Error> {
    if reserved.names.contains(&name.text) {
        return Err(Error::new(name.at, format!("the name `{}` is reserved", name.text)));
    }
    if reserved.numbers.iter().any(|(first, last)| (*first..=*last).contains(&number)) {
        return Err(Error::new(at, format!("the number {number} is reserved")));
    }
    Ok(())
}

/// The name of a field in JSON: without its underscores, and with a capital after each one.
fn in_json(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut is_after = false;
    for c in name.chars() {
        if c == '_' {
            is_after = true;
        } else {
            out.push(if is_after { c.to_ascii_uppercase() } else { c });
            is_after = false;
        }
    }
    out
}
