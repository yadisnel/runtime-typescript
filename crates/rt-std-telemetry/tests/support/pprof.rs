//! A reader of the format of `pprof`, with the numbers of the fields of `profile.proto`.

use std::collections::{HashMap, HashSet};

use rt_deflate::gzip::decompress;

/// A field of a message: its number, and its number or its bytes.
#[derive(Clone, Debug)]
enum Value {
    Number(u64),
    Bytes(Vec<u8>),
}

type Message = Vec<(u64, Value)>;

fn varint(bytes: &mut &[u8]) -> u64 {
    let (mut number, mut shift) = (0, 0);
    loop {
        let (first, rest) = bytes.split_first().expect("a whole number");
        *bytes = rest;
        number |= u64::from(first & 0x7f) << shift;
        shift += 7;
        if first & 0x80 == 0 {
            return number;
        }
    }
}

fn fields(mut bytes: &[u8]) -> Message {
    let mut all = Vec::new();
    while !bytes.is_empty() {
        let tag = varint(&mut bytes);
        let value = match tag & 7 {
            0 => Value::Number(varint(&mut bytes)),
            2 => {
                let length = usize::try_from(varint(&mut bytes)).expect("a length");
                let (own, rest) = bytes.split_at(length);
                bytes = rest;
                Value::Bytes(own.to_vec())
            }
            other => panic!("a profile has no field of the type {other}"),
        };
        all.push((tag >> 3, value));
    }
    all
}

/// The numbers of `field`.
fn numbers(message: &Message, field: u64) -> Vec<u64> {
    let own = message.iter().filter(|(number, _)| *number == field);
    own.map(|(_, value)| if let Value::Number(number) = value { *number } else { panic!("{field}") }).collect()
}

fn bytes(message: &Message, field: u64) -> impl Iterator<Item = &[u8]> {
    let own = message.iter().filter(move |(number, _)| *number == field);
    own.map(move |(_, value)| if let Value::Bytes(bytes) = value { bytes.as_slice() } else { panic!("{field}") })
}

/// The messages of `field`.
fn messages(message: &Message, field: u64) -> Vec<Message> {
    bytes(message, field).map(fields).collect()
}

/// A stack, from the function that ran on: each one with its line. The numbers are the samples and their nanoseconds.
#[derive(Debug, PartialEq)]
pub struct Sample {
    pub stack: Vec<(String, u64)>,
    pub numbers: Vec<u64>,
    pub core: u64,
}

pub struct Profile {
    message: Message,
    texts: Vec<String>,
}

impl Profile {
    /// The profile of a file, whose texts are there once and begin with the empty one.
    pub fn read(file: &[u8]) -> Self {
        let message = fields(&decompress(file).expect("gzip"));
        let texts: Vec<String> =
            bytes(&message, 6).map(|text| String::from_utf8(text.to_vec()).expect("a text")).collect();
        assert_eq!(texts[0], "");
        assert_eq!(texts.iter().collect::<HashSet<_>>().len(), texts.len());
        Self { message, texts }
    }

    fn text(&self, number: u64) -> String {
        self.texts[usize::try_from(number).expect("a place")].clone()
    }

    /// The only number of `field`.
    pub fn number(&self, field: u64) -> u64 {
        numbers(&self.message, field)[0]
    }

    /// The names and the units of `field`.
    pub fn kinds(&self, field: u64) -> Vec<[String; 2]> {
        let kinds = messages(&self.message, field);
        kinds.iter().map(|kind| [1, 2].map(|part| self.text(numbers(kind, part)[0]))).collect()
    }

    pub fn samples(&self) -> Vec<Sample> {
        let functions: HashMap<u64, String> = messages(&self.message, 5)
            .iter()
            .map(|function| (numbers(function, 1)[0], self.text(numbers(function, 2)[0])))
            .collect();
        let line = |line: &Message| {
            (functions[&numbers(line, 1)[0]].clone(), numbers(line, 2).first().copied().unwrap_or_default())
        };
        let places: HashMap<u64, Vec<(String, u64)>> = messages(&self.message, 4)
            .iter()
            .map(|place| (numbers(place, 1)[0], messages(place, 4).iter().map(line).collect()))
            .collect();
        let sample = |sample: &Message| {
            let label = &messages(sample, 3)[0];
            assert_eq!(self.text(numbers(label, 1)[0]), "core");
            Sample {
                stack: numbers(sample, 1).iter().flat_map(|place| places[place].clone()).collect(),
                numbers: numbers(sample, 2),
                core: numbers(label, 3).first().copied().unwrap_or_default(),
            }
        };
        messages(&self.message, 2).iter().map(sample).collect()
    }
}
