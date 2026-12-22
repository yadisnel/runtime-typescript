//! Case, normalization and segments against the pinned Node, over texts of letters, marks and punctuation taken at
//! random from blocks with rules of their own.
#![cfg(target_os = "linux")]

mod support;

use std::fmt::Write as _;
use std::process::Command;

use rt_cldr::case::{self, Language};
use rt_cldr::{Form, Granularity, breaks, normalize};

/// Blocks to take code points from; only the syllables of Korean are letters whose words ICU finds with a dictionary.
const BLOCKS: [(u32, u32); 22] = [
    (0x20, 0x7E),
    (0x20, 0x7E),
    (0xA0, 0x17F),
    (0x1C4, 0x1F5),
    (0x300, 0x345),
    (0x370, 0x3FF),
    (0x370, 0x3FF),
    (0x400, 0x45F),
    (0x531, 0x587),
    (0x5D0, 0x5F4),
    (0x620, 0x669),
    (0x900, 0x97F),
    (0x10A0, 0x10FF),
    (0x1100, 0x11FF),
    (0x1E00, 0x1EFF),
    (0x1F00, 0x1FFF),
    (0x2000, 0x2064),
    (0xAC00, 0xAC40),
    (0xD7F0, 0xDC10),
    (0xFB00, 0xFB17),
    (0x1F1E6, 0x1F1FF),
    (0x1F468, 0x1F469),
];
/// Code points that the rules name.
const NAMED: [u32; 24] = [
    0x49, 0x69, 0x4A, 0x6A, 0x130, 0x131, 0x307, 0x323, 0x3A3, 0x3C3, 0x389, 0x3AE, 0x345, 0x308,
    0x301, 0x587, 0x2E, 0x27, 0x3A, 0x2C, 0x200D, 0xFE0F, 0x0D, 0x0A,
];
const TEXTS: usize = 20_000;
/// The place of the words in the answers.
const WORDS: usize = 15;

/// What Node says of each text: a line per text, its answers separated by `|`.
const PROGRAM: &str = r"
const hex = s => [...s].map(c => c.codePointAt(0).toString(16)).join(' ');
const segmenters = ['grapheme', 'word', 'sentence'].map(granularity => new Intl.Segmenter('en', { granularity }));
const out = [];
for (const line of require('fs').readFileSync(0, 'utf8').trim().split('\n')) {
  const s = line.split(' ').map(h => String.fromCodePoint(parseInt(h, 16))).join('');
  const parts = [];
  for (const locale of ['en', 'tr', 'lt', 'el', 'hy']) {
    parts.push(hex(s.toLocaleLowerCase(locale)), hex(s.toLocaleUpperCase(locale)));
  }
  for (const form of ['NFC', 'NFD', 'NFKC', 'NFKD']) parts.push(hex(s.normalize(form)));
  for (const segmenter of segmenters) {
    parts.push([...segmenter.segment(s)].map(x => (x.index + x.segment.length).toString(16)).join(' '));
  }
  out.push(parts.join('|'));
}
process.stdout.write(out.join('\n'));
";

/// A generator of numbers that gives the same ones each time (`xorshift64*`).
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n
    }

    fn text(&mut self) -> Vec<u32> {
        let blocks = [self.below(BLOCKS.len()), self.below(BLOCKS.len())];
        let mut text = Vec::new();
        for _ in 0..=self.below(11) {
            if self.below(3) == 0 {
                text.push(NAMED[self.below(NAMED.len())]);
                continue;
            }
            let (lo, hi) = BLOCKS[blocks[self.below(2)]];
            text.push(lo + self.below((hi - lo + 1) as usize) as u32);
        }
        // A string of JavaScript joins a pair of surrogates in one code point.
        for at in 1..text.len() {
            if (0xD800..0xDC00).contains(&text[at - 1]) && (0xDC00..0xE000).contains(&text[at]) {
                text[at] = 0x20;
            }
        }
        text
    }
}

fn hex(numbers: impl IntoIterator<Item = usize>) -> String {
    let all: Vec<String> = numbers.into_iter().map(|n| format!("{n:x}")).collect();
    all.join(" ")
}

fn units(cps: impl IntoIterator<Item = u32>) -> String {
    hex(cps.into_iter().map(|cp| cp as usize))
}

fn answers(text: &[u32]) -> Vec<String> {
    let mut out = Vec::new();
    for tag in ["en", "tr", "lt", "el", "hy"] {
        out.push(units(case::lower(Language::of(tag), text)));
        out.push(units(case::upper(Language::of(tag), text)));
    }
    for form in [Form::Nfc, Form::Nfd, Form::Nfkc, Form::Nfkd] {
        out.push(units(normalize(form, text.iter().copied())));
    }
    let mut end = 0;
    let places: Vec<(usize, u32)> = text
        .iter()
        .map(|&cp| {
            end += 1 + usize::from(cp > 0xFFFF);
            (end - 1 - usize::from(cp > 0xFFFF), cp)
        })
        .collect();
    for granularity in [Granularity::Grapheme, Granularity::Word, Granularity::Sentence] {
        out.push(hex(breaks(granularity, places.iter().copied(), end)));
    }
    out
}

#[test]
fn texts_at_random_give_what_node_gives() {
    let node = std::env::var("RT_NODE").expect("RT_NODE, the pinned Node");
    let mut random = Random(0x5EED_0019);
    let texts: Vec<Vec<u32>> = (0..TEXTS).map(|_| random.text()).collect();
    let mut input = String::new();
    for text in &texts {
        writeln!(input, "{}", units(text.iter().copied())).unwrap();
    }
    let file = std::env::temp_dir().join(format!("rt-text-node-{}.txt", std::process::id()));
    std::fs::write(&file, input).unwrap();
    let stdin = std::fs::File::open(&file).unwrap();
    let out = Command::new(node).args(["-e", PROGRAM]).stdin(stdin).output().unwrap();
    std::fs::remove_file(&file).unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let said = String::from_utf8(out.stdout).unwrap();
    assert_eq!(said.lines().count(), TEXTS);
    for (text, line) in texts.iter().zip(said.lines()) {
        let korean = text.iter().any(|cp| (0xAC00..0xD7A4).contains(cp));
        for (n, (ours, theirs)) in answers(text).iter().zip(line.split('|')).enumerate() {
            assert!(
                ours == theirs || korean && n == WORDS,
                "answer {n} for {text:x?}: {ours}, not {theirs}"
            );
        }
    }
}
