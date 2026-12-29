//! The lines of a prompt.

use std::io::{self, BufReader, Read};

use rt_std_cli::input::line;

#[test]
fn each_line_has_its_end_and_the_last_text_is_empty() {
    let mut input: &[u8] = b"one\ntwo\r\n\nlast";
    let lines: Vec<String> = (0..6).map(|_| line(&mut input).expect("a line")).collect();
    assert_eq!(lines, ["one\n", "two\r\n", "\n", "last", "", ""]);
}

#[test]
fn a_byte_that_is_no_text_is_the_character_of_replacement() {
    assert_eq!(line(&mut &b"a\xffb\n"[..]).expect("a line"), "a\u{fffd}b\n");
}

struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::other("broken"))
    }
}

#[test]
fn an_error_of_the_input_is_given() {
    assert_eq!(line(&mut BufReader::new(Broken)).expect_err("an error").to_string(), "broken");
}
