//! The TypeScript that reads the inputs of the server functions and writes their outputs. Each type with parts has a
//! function for each way, `r<n>` or `s<n>`, with the type of its values, `V<n>` or `O<n>`, and the one of its form in
//! JSON, `R<n>` or `S<n>`.

use std::collections::HashMap;
use std::fmt::Write as _;

use super::{LIST, NULL, NUMBER, NUMBERS, OBJECT, Refused, Scalar, Shape, Shapes, is_brand, meet};
use crate::binder::Checker;
use crate::intern::{Property, TypeId, well_known};
use crate::ir::{FunctionKind, ServerFunction};

/// What the module of the functions takes from the library for this code.
pub(crate) const PARTS: &str = "import {
  HashMap, HashSet, absent, decimal, held, heldLong, isList, madeOfTexts, readBig, readBytes, readDate, readDecimal,
  readLong, readNumber, readSingle, readUnsigned, readUrl, same, textIn, wireOf, writeBig, writeBytes, writeDate,
  writeDecimal, writeLong, writeNumber, writeSingle, writeUnsigned, writeUrl, type BigText, type BytesText,
  type DecimalText, type LongText, type Special, type UnsignedText, type UrlText,
} from \"rt:http/functions\";
";

/// Which way a value goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Way {
    /// From JSON.
    Read,
    /// To JSON.
    Write,
}

/// How the values of a type go one way.
#[derive(Clone, Debug)]
struct Form {
    /// The type.
    own: String,
    /// The type of what JSON has.
    wire: String,
    /// The function that makes one of the other; none when they are the same.
    change: Option<String>,
}

impl Form {
    fn same(text: String) -> Self {
        Self { own: text.clone(), wire: text, change: None }
    }

    /// The other form of `value`.
    fn of(&self, value: &str) -> String {
        self.change.as_ref().map_or_else(|| value.to_owned(), |change| format!("{change}({value})"))
    }
}

/// An element of a list, which may be `undefined`: JSON has `null` there.
struct Part {
    /// None when it is always `undefined`.
    form: Option<Form>,
    may_miss: bool,
    /// Whether `null` is one of its values.
    has_null: bool,
    way: Way,
}

impl Part {
    fn own(&self) -> String {
        match &self.form {
            None => "undefined".to_owned(),
            Some(form) if self.may_miss => format!("{} | undefined", form.own),
            Some(form) => form.own.clone(),
        }
    }

    fn wire(&self) -> String {
        match &self.form {
            None => "null".to_owned(),
            Some(form) if self.may_miss => format!("{} | null", form.wire),
            Some(form) => form.wire.clone(),
        }
    }

    fn of(&self, value: &str) -> String {
        let (gone, instead) = if self.way == Way::Read { ("null", "undefined") } else { ("undefined", "null") };
        match &self.form {
            None => instead.to_owned(),
            Some(form) if self.may_miss && !(self.way == Way::Read && self.has_null) => {
                format!("{value} === {gone} ? {instead} : {}", form.of(value))
            }
            Some(form) => form.of(value),
        }
    }
}

/// The text of the properties of an object.
#[derive(Default)]
struct Fields {
    /// Their types, and those of what JSON has.
    owns: Vec<String>,
    wires: Vec<String>,
    /// The values of those that every object has.
    sure: Vec<String>,
    /// What gives the others to the object `made`.
    maybe: String,
}

/// A member of a union.
struct Member {
    place: usize,
    form: Form,
    /// What tells its values in a running program.
    kind: String,
    kinds: u8,
    is_plain: bool,
    /// The scalar it is, if it is one.
    scalar: Option<&'static Scalar>,
    /// What tells an object from the other ones of the union.
    mark: Option<String>,
}

/// Writes the code for the functions of a program.
pub(crate) struct Coder<'c> {
    shapes: Shapes<'c>,
    out: String,
    forms: HashMap<(TypeId, Way), Form>,
}

impl<'c> Coder<'c> {
    pub fn new(checker: &'c mut Checker) -> Self {
        Self { shapes: Shapes::new(checker), out: String::new(), forms: HashMap::new() }
    }

    /// The code that [`Self::function`] wrote.
    pub fn finish(self) -> String {
        self.out
    }

    /// Writes what `function`, whose name in the module is `name`, does with its input and its output.
    ///
    /// # Errors
    ///
    /// The type that has no form, with whether it is of the output.
    pub fn function(&mut self, name: &str, function: &ServerFunction) -> Result<(), (bool, Refused)> {
        let mut parts = self.input(function).map_err(|refused| (false, refused))?;
        parts.extend(self.output(function).map_err(|refused| (true, refused))?);
        self.line(&format!("{name}.wire$.coder = {{\n  {},\n}};\n", parts.join(",\n  ")));
        Ok(())
    }

    fn input(&mut self, function: &ServerFunction) -> Result<Vec<String>, Refused> {
        // The type of an input that a function does not name is `unknown`.
        let (rest, may_miss) = if self.shapes.expanded(function.input) == well_known::UNKNOWN {
            (None, true)
        } else {
            self.shapes.without_undefined(function.input)
        };
        let mut parts = vec![format!("isOptional: {may_miss}")];
        let Some(ty) = rest else {
            parts.extend(["nothing", "reads"].map(|name| format!("{name}: () => undefined")));
            return Ok(parts);
        };
        let nothing = if may_miss { "undefined".to_owned() } else { self.made(ty, "absent", "")? };
        parts.push(format!("nothing: () => {nothing}"));
        parts.push(format!("reads: (text) => {}", self.read(ty)?));
        let has_form = matches!(function.kind, FunctionKind::Action | FunctionKind::Form);
        if has_form && self.comes_from_texts(ty)? {
            let made = if self.shapes.is_plain(ty, &mut Vec::new())? {
                "madeOfTexts(names, values)".to_owned()
            } else {
                let own = self.form(ty, Way::Read)?.own;
                self.named(ty, format!("madeOfTexts<{own}>(names, values)"))?
            };
            parts.push(format!("fields: (names, values) => {made}"));
        }
        Ok(parts)
    }

    fn output(&mut self, function: &ServerFunction) -> Result<Vec<String>, Refused> {
        let (rest, may_miss) = self.shapes.without_undefined(function.output);
        let returns = function.kind == FunctionKind::Form;
        let Some(ty) = rest else {
            let mut parts = vec!["writes: () => undefined".to_owned()];
            if returns {
                parts.push("returns: () => undefined".to_owned());
            }
            return Ok(parts);
        };
        let text = if self.shapes.is_plain(ty, &mut Vec::new())? {
            "textIn(output)".to_owned()
        } else {
            let form = self.form(ty, Way::Write)?;
            let value = self.named(ty, "output".to_owned())?;
            format!("textIn<{}>({})", form.wire, form.of(&value))
        };
        let text = if may_miss { format!("output === undefined ? undefined : {text}") } else { text };
        let mut parts = vec![format!("writes: (output) => {text}")];
        if returns {
            let read = self.read(ty)?;
            let gone = if may_miss { "text === \"\" ? undefined : " } else { "" };
            parts.push(format!("returns: (text) => {gone}{read}"));
        }
        Ok(parts)
    }

    /// What reads the text of a `ty`.
    fn read(&mut self, ty: TypeId) -> Result<String, Refused> {
        self.made(ty, "wireOf", "text")
    }

    /// The `ty` made of what `function` of the library gives for `argument`.
    fn made(&mut self, ty: TypeId, function: &str, argument: &str) -> Result<String, Refused> {
        if self.shapes.is_plain(ty, &mut Vec::new())? {
            return Ok(format!("{function}({argument})"));
        }
        let form = self.form(ty, Way::Read)?;
        self.named(ty, form.of(&format!("{function}<{}>({argument})", form.wire)))
    }

    /// `value`, whose type is `ty` on one side and the one of this module on the other. They are the same unless `ty`
    /// has a member of an enum, which only the name of the enum gives.
    fn named(&mut self, ty: TypeId, value: String) -> Result<String, Refused> {
        Ok(if self.shapes.has_enum(ty, &mut Vec::new())? { format!("same({value})") } else { value })
    }

    fn line(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push('\n');
    }

    /// How the values of `ty` go in the way `way`.
    fn form(&mut self, ty: TypeId, way: Way) -> Result<Form, Refused> {
        let shape = self.shapes.of(ty)?;
        match &shape {
            Shape::Plain { text, .. } => return Ok(Form::same(text.clone())),
            Shape::Scalar(scalar) => return Ok(of_scalar(scalar, way)),
            _ => {}
        }
        let object = self.shapes.expanded(ty);
        if let Some(form) = self.forms.get(&(object, way)) {
            return Ok(form.clone());
        }
        // The interface that this module declares for a type of the program does not give it a name.
        let types = &mut self.shapes.checker.types;
        if types.name(object).is_none() {
            types.set_written(object);
        }
        let place = self.forms.len();
        let [own, wire, change] = match way {
            Way::Read => ["V", "R", "r"],
            Way::Write => ["O", "S", "s"],
        }
        .map(|start| format!("{start}{place}"));
        let is_plain = self.shapes.is_plain(ty, &mut Vec::new())?;
        let form = if is_plain { Form::same(own) } else { Form { own, wire, change: Some(change) } };
        // A type that has itself inside finds its names here.
        self.forms.insert((object, way), form.clone());
        match shape {
            Shape::List(element) => self.list(&form, element, way)?,
            Shape::Tuple(elements) => self.tuple(&form, &elements, way)?,
            Shape::Collection { name, parts } => self.collection(&form, &name, &parts, way)?,
            Shape::Object(properties) => self.object(&form, &properties, way)?,
            Shape::Union(members) => self.union(&form, (ty, &members), way)?,
            Shape::Branded { base, brands } => return self.branded((object, way), form, base, &brands),
            Shape::Plain { .. } | Shape::Scalar(_) => {}
        }
        Ok(form)
    }

    fn part(&mut self, ty: TypeId, way: Way) -> Result<Part, Refused> {
        let (rest, may_miss) = self.shapes.without_undefined(ty);
        let Some(rest) = rest else { return Ok(Part { form: None, may_miss, has_null: false, way }) };
        let has_null = self.shapes.has_null(rest);
        Ok(Part { form: Some(self.form(rest, way)?), may_miss, has_null, way })
    }

    /// Writes the types of `form`.
    fn types(&mut self, form: &Form, own: &str, wire: &str) {
        self.line(&format!("type {} = {own};", form.own));
        if form.change.is_some() {
            self.line(&format!("type {} = {wire};", form.wire));
        }
    }

    /// Writes the function of `form`, if it has one: `body` makes one value of the other, which is `v`.
    fn function_of(&mut self, form: &Form, way: Way, body: &str) {
        let Some(name) = &form.change else { return };
        let (from, to) = if way == Way::Read { (&form.wire, &form.own) } else { (&form.own, &form.wire) };
        let text = format!("function {name}(v: {from}): {to} {{\n{body}}}\n");
        self.line(&text);
    }

    fn list(&mut self, form: &Form, element: TypeId, way: Way) -> Result<(), Refused> {
        let part = self.part(element, way)?;
        let (own, wire) = (part.own(), part.wire());
        let (readonly, made) = if way == Way::Read { ("", &own) } else { ("readonly ", &wire) };
        self.types(form, &format!("{readonly}({own})[]"), &format!("({wire})[]"));
        self.function_of(form, way, &format!("  return v.map((one): {made} => {});\n", part.of("one")));
        Ok(())
    }

    fn tuple(&mut self, form: &Form, elements: &[TypeId], way: Way) -> Result<(), Refused> {
        let parts = elements.iter().map(|element| self.part(*element, way)).collect::<Result<Vec<_>, _>>()?;
        let all = |text: fn(&Part) -> String| format!("[{}]", parts.iter().map(text).collect::<Vec<_>>().join(", "));
        let readonly = if way == Way::Read { "" } else { "readonly " };
        self.types(form, &format!("{readonly}{}", all(Part::own)), &all(Part::wire));
        let names: Vec<String> = (0..parts.len()).map(|at| format!("p{at}")).collect();
        let values: Vec<String> = parts.iter().zip(&names).map(|(part, name)| part.of(name)).collect();
        let body = format!("  const [{}] = v;\n  return [{}];\n", names.join(", "), values.join(", "));
        self.function_of(form, way, &body);
        Ok(())
    }

    fn collection(&mut self, form: &Form, name: &str, given: &[TypeId], way: Way) -> Result<(), Refused> {
        let parts = given.iter().map(|part| self.part(*part, way)).collect::<Result<Vec<_>, _>>()?;
        let [own, wire] = [Part::own, Part::wire].map(|text| parts.iter().map(text).collect::<Vec<_>>().join(", "));
        let has_keys = parts.len() > 1;
        let class = name.trim_start_matches("Readonly");
        let is_open = way == Way::Write && matches!(class, "Map" | "Set");
        let shown = if is_open { format!("Readonly{class}") } else { class.to_owned() };
        let [own_item, item] = [&own, &wire].map(|text| if has_keys { format!("[{text}]") } else { text.clone() });
        self.types(form, &format!("{shown}<{own}>"), &format!("({item})[]"));
        let value = if let [only] = &parts[..] {
            only.of("one")
        } else {
            let values: Vec<String> =
                parts.iter().enumerate().map(|(at, part)| part.of(&format!("one[{at}]"))).collect();
            format!("[{}]", values.join(", "))
        };
        let body = match way {
            Way::Read => format!("  return new {class}<{own}>(v.map((one): {own_item} => {value}));\n"),
            Way::Write => format!("  return [...v].map((one): {item} => {value});\n"),
        };
        self.function_of(form, way, &body);
        Ok(())
    }

    fn object(&mut self, form: &Form, properties: &[Property], way: Way) -> Result<(), Refused> {
        let (brands, own): (Vec<&Property>, Vec<&Property>) = properties.iter().partition(|one| is_brand(one));
        let mut fields = Fields::default();
        for property in own {
            self.field(&mut fields, property, way)?;
        }
        let Fields { mut owns, wires, sure, maybe } = fields;
        let brands: Vec<Property> = brands.into_iter().cloned().collect();
        owns.extend(self.shapes.brands(&brands).unwrap_or_default());
        self.line(&format!("interface {} {{ {} }}", form.own, owns.join("; ")));
        if form.change.is_some() {
            self.line(&format!("interface {} {{ {} }}", form.wire, wires.join("; ")));
        }
        let made = if way == Way::Read { &form.own } else { &form.wire };
        let result =
            if way == Way::Read && !brands.is_empty() { format!("held<{made}>(made)") } else { "made".to_owned() };
        let body = format!("  const made: {made} = {{ {} }};\n{maybe}  return {result};\n", sure.join(", "));
        self.function_of(form, way, &body);
        Ok(())
    }

    /// Adds `property`, one that is no brand, to the `fields` of its object.
    fn field(&mut self, fields: &mut Fields, property: &Property, way: Way) -> Result<(), Refused> {
        let (rest, had) = self.shapes.without_undefined(property.ty);
        let (key, at) = (format!("{:?}", property.name), access(&property.name));
        let inside = rest.map(|rest| self.form(rest, way)).transpose().map_err(|no| no.inside(&property.name))?;
        let Some(inside) = inside else {
            fields.owns.push(format!("{key}?: undefined"));
            if way == Way::Read && !property.optional {
                fields.sure.push(format!("{key}: undefined"));
            }
            return Ok(());
        };
        let (may_miss, value) = (property.optional || had, inside.of(&format!("v{at}")));
        let mark = if property.optional { "?" } else { "" };
        let missing = if had { " | undefined" } else { "" };
        fields.owns.push(format!("{key}{mark}: {}{missing}", inside.own));
        fields.wires.push(format!("{key}{}: {}", if may_miss { "?" } else { "" }, inside.wire));
        if !may_miss {
            fields.sure.push(format!("{key}: {value}"));
        } else if way == Way::Read && !property.optional {
            fields.sure.push(format!("{key}: v{at} === undefined ? undefined : {value}"));
        } else {
            write!(fields.maybe, "  if (v{at} !== undefined) {{\n    made{at} = {value};\n  }}\n")
                .expect("a text takes what is written in it");
        }
        Ok(())
    }

    /// A type with brands: JSON checks those of a value that it has as it is, and the value has the others checked.
    fn branded(&mut self, at: (TypeId, Way), form: Form, base: TypeId, brands: &str) -> Result<Form, Refused> {
        let way = at.1;
        let inside = self.form(base, way)?;
        let own = format!("(({}) & {brands})", inside.own);
        let shape = self.shapes.of(base)?;
        let is_number = matches!(shape, Shape::Scalar(scalar) if scalar.kinds == NUMBERS.kinds);
        let is_long = matches!(shape, Shape::Scalar(Scalar { name: "i64" | "u64", .. }));
        let form = match way {
            _ if inside.change.is_none() => Form::same(own),
            Way::Read if is_number => Form::same(own),
            Way::Write => Form { own, ..inside },
            Way::Read => {
                self.types(&form, &own, &inside.wire);
                let checked = if is_long { "heldLong" } else { "held" };
                let value = if is_long { "v".to_owned() } else { inside.of("v") };
                let body = format!("  return {checked}<{}>({value});\n", form.own);
                self.function_of(&form, way, &body);
                form
            }
        };
        self.forms.insert(at, form.clone());
        Ok(form)
    }

    fn union(&mut self, form: &Form, (ty, types): (TypeId, &[TypeId]), way: Way) -> Result<(), Refused> {
        let refused = Refused { path: String::new(), ty };
        let types: Vec<TypeId> = types.iter().copied().filter(|one| *one != well_known::UNDEFINED).collect();
        let mut members = self.members(&types, way)?;
        let objects: Vec<usize> = (0..members.len()).filter(|at| members[*at].kind == "object").collect();
        let has_marks = objects.len() < 2 || self.mark(&mut members, &objects, &types);
        let is_told = |one: &Member, other: &Member| {
            !meet(one.kinds, other.kinds)
                || one.is_plain && other.is_plain
                || has_marks && one.kinds == OBJECT && other.kinds == OBJECT
        };
        let is_alone = every_pair(&members, is_told);
        let is_known = |one: &Member, other: &Member| {
            is_alone && one.is_plain && other.is_plain || one.kind != other.kind || one.mark.is_some()
        };
        if !every_pair(&members, is_known) {
            return Err(refused);
        }
        let own: Vec<&str> = members.iter().map(|member| member.form.own.as_str()).collect();
        let wire: Vec<String> = members
            .iter()
            .map(
                |Member { place, form, .. }| {
                    if is_alone { form.wire.clone() } else { format!("[{place}, {}]", form.wire) }
                },
            )
            .collect();
        self.types(form, &own.join(" | "), &wire.join(" | "));
        let has_lists = members.iter().any(|member| member.kinds == LIST);
        members.sort_by_key(|member| order(&member.kind));
        let body = if is_alone { alone(&members, way, has_lists) } else { placed(&members, way, has_lists) };
        self.function_of(form, way, &body);
        Ok(())
    }

    fn members(&mut self, types: &[TypeId], way: Way) -> Result<Vec<Member>, Refused> {
        let mut members = Vec::new();
        for (place, one) in types.iter().enumerate() {
            let scalar = if let Shape::Scalar(scalar) = self.shapes.of(*one)? { Some(scalar) } else { None };
            members.push(Member {
                place,
                form: self.form(*one, way)?,
                kind: self.shapes.kind(*one)?,
                kinds: self.shapes.kinds(*one)?,
                is_plain: self.shapes.is_plain(*one, &mut Vec::new())?,
                scalar,
                mark: None,
            });
        }
        Ok(members)
    }

    /// Gives each object of a union what tells it from the others. Whether they have a property that does.
    fn mark(&mut self, members: &mut [Member], objects: &[usize], types: &[TypeId]) -> bool {
        let types: Vec<TypeId> = objects.iter().map(|at| types[*at]).collect();
        let Some((name, values)) = self.shapes.discriminant(&types) else { return false };
        let at = access(&name);
        for (object, values) in objects.iter().zip(values) {
            let any: Vec<String> = values.iter().map(|value| format!("v{at} === {value}")).collect();
            members[*object].mark = Some(format!("({})", any.join(" || ")));
        }
        true
    }

    /// Whether the fields of a form make a `ty`.
    fn comes_from_texts(&mut self, ty: TypeId) -> Result<bool, Refused> {
        let Shape::Object(properties) = self.shapes.of(ty)? else { return Ok(false) };
        for property in properties {
            if !self.is_textual(property.ty, true)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn is_textual(&mut self, ty: TypeId, may_be_list: bool) -> Result<bool, Refused> {
        let (Some(rest), had) = self.shapes.without_undefined(ty) else { return Ok(false) };
        if had && !may_be_list {
            return Ok(false);
        }
        Ok(match self.shapes.of(rest)? {
            Shape::Plain { kinds, .. } => kinds != NULL,
            Shape::Scalar(scalar) => scalar.kind == "number",
            Shape::List(element) => may_be_list && self.is_textual(element, false)?,
            Shape::Branded { base, .. } => self.is_textual(base, may_be_list)?,
            Shape::Union(members) => {
                let mut lists = 0;
                for member in members {
                    lists += usize::from(self.shapes.kinds(member)? == LIST);
                    if !self.is_textual(member, may_be_list)? {
                        return Ok(false);
                    }
                }
                lists < 2
            }
            Shape::Tuple(_) | Shape::Collection { .. } | Shape::Object(_) => false,
        })
    }
}

fn of_scalar(scalar: &Scalar, way: Way) -> Form {
    let own = match (scalar.name, way) {
        // The bytes that are read have a buffer of their own.
        ("Uint8Array", Way::Read) => "Uint8Array<ArrayBuffer>",
        (name, _) => name,
    };
    let (wire, change) = if way == Way::Read { (scalar.read, scalar.reads) } else { (scalar.written, scalar.writes) };
    Form { own: own.to_owned(), wire: wire.to_owned(), change: Some(change.to_owned()) }
}

/// How a program reads the property `name` of a value.
fn access(name: &str) -> String {
    let is_letter = |c: char| c.is_ascii_alphabetic() || c == '_' || c == '$';
    let is_name = name.starts_with(is_letter) && name.chars().all(|c| is_letter(c) || c.is_ascii_digit());
    if is_name { format!(".{name}") } else { format!("[{name:?}]") }
}

fn every_pair(members: &[Member], holds: impl Fn(&Member, &Member) -> bool) -> bool {
    members.iter().enumerate().all(|(at, one)| members[..at].iter().all(|other| holds(one, other)))
}

/// When a member of a union is asked for: what an earlier one is, a later one is not.
fn order(kind: &str) -> u8 {
    match kind {
        "null" => 0,
        "number" | "string" | "boolean" | "bigint" => 3,
        "list" => 2,
        "object" => 4,
        // A literal, or the name of a class.
        _ => 1,
    }
}

/// Whether `v` is a value of `member`.
fn is_own(member: &Member, has_lists: bool) -> String {
    match member.kind.as_str() {
        "number" | "string" | "boolean" | "bigint" => format!("typeof v === \"{}\"", member.kind),
        "list" => "isList(v)".to_owned(),
        "object" => is_object(member, has_lists),
        name if name.starts_with(|c: char| c.is_ascii_uppercase()) || name == "decimal" => {
            format!("v instanceof {name}")
        }
        literal => format!("v === {literal}"),
    }
}

/// Whether `v`, which JSON has, is one of `member`.
fn is_wire(member: &Member, has_lists: bool) -> String {
    match member.scalar {
        Some(scalar) if scalar.kinds == NUMBERS.kinds => {
            let specials = super::SPECIALS.map(|text| format!(" || v === {text:?}"));
            format!("typeof v === \"number\"{}", specials.concat())
        }
        Some(scalar) if scalar.kinds == NUMBER | NULL => "typeof v === \"number\" || v === null".to_owned(),
        Some(_) => "typeof v === \"string\"".to_owned(),
        None if member.kinds == LIST => "isList(v)".to_owned(),
        None if member.kinds == OBJECT => is_object(member, has_lists),
        None => is_own(member, has_lists),
    }
}

fn is_object(member: &Member, has_lists: bool) -> String {
    let no_list = if has_lists { " && !isList(v)" } else { "" };
    let mark = member.mark.as_ref().map(|mark| format!(" && {mark}")).unwrap_or_default();
    format!("typeof v === \"object\" && v !== null{no_list}{mark}")
}

/// The code that gives `made` when `test`, or always when there is none.
fn returned(test: Option<&str>, made: &str) -> String {
    match test {
        Some(test) => format!("  if ({test}) {{\n    return {made};\n  }}\n"),
        None => format!("  return {made};\n"),
    }
}

/// The body for a union whose members JSON tells apart.
fn alone(members: &[Member], way: Way, has_lists: bool) -> String {
    let changed: Vec<&Member> = members.iter().filter(|member| member.form.change.is_some()).collect();
    let has_others = changed.len() < members.len();
    let one = |(at, member): (usize, &&Member)| {
        let test = if way == Way::Read { is_wire(member, has_lists) } else { is_own(member, has_lists) };
        let is_last = at + 1 == changed.len() && !has_others;
        returned((!is_last).then_some(&test), &member.form.of("v"))
    };
    let body: String = changed.iter().enumerate().map(one).collect();
    if has_others { body + &returned(None, "v") } else { body }
}

/// The body for a union whose values say which member they are of.
fn placed(members: &[Member], way: Way, has_lists: bool) -> String {
    let one = |(at, member): (usize, &Member)| {
        let place = member.place;
        let (test, made) = match way {
            Way::Read => (format!("v[0] === {place}"), member.form.of("v[1]")),
            Way::Write => (is_own(member, has_lists), format!("[{place}, {}]", member.form.of("v"))),
        };
        returned((at + 1 < members.len()).then_some(&test), &made)
    };
    members.iter().enumerate().map(one).collect()
}
