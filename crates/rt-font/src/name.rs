//! The table `name`: what a font is called.

use crate::data::Data;
use crate::sfnt::Font;

/// The family with every weight of it, and the one of the old systems, which know four styles.
const FAMILIES: [u16; 2] = [16, 1];
const ENGLISH: u16 = 0x0409;
const WINDOWS: u16 = 3;
const MACINTOSH: u16 = 1;
/// The bytes of the longest name that is read. Those of the real families have some tens.
const LONGEST: usize = 1024;

/// A name in the table.
struct Name {
    text: String,
    is_english: bool,
}

/// Reads the record at `at`, when it is the name `wanted`.
fn name(table: Data<'_>, at: usize, wanted: u16) -> Option<Name> {
    if table.u16(at + 6)? != wanted {
        return None;
    }
    let (platform, language) = (table.u16(at)?, table.u16(at + 4)?);
    let length = table.index(at + 8).filter(|length| *length <= LONGEST)?;
    let bytes = table.bytes(table.index(4)? + table.index(at + 10)?, length)?;
    let text = if platform == MACINTOSH {
        // Its characters after ASCII depend on the script, so only a name in ASCII is read.
        str::from_utf8(bytes).ok().filter(|text| text.is_ascii())?.to_owned()
    } else {
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
        String::from_utf16(&units).ok()?
    };
    let is_english = if platform == WINDOWS { language == ENGLISH } else { language == 0 };
    (!text.is_empty()).then_some(Name { text, is_english })
}

impl Font {
    /// The name of its family, in English when it has it.
    #[must_use]
    pub fn family(&self) -> Option<String> {
        let table = self.table(*b"name")?;
        FAMILIES
            .iter()
            .find_map(|wanted| {
                let names = (0..table.index(2)?).filter_map(|place| name(table, 6 + 12 * place, *wanted));
                names.reduce(|best, other| if other.is_english && !best.is_english { other } else { best })
            })
            .map(|name| name.text)
    }
}
