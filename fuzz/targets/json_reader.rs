//! crates: rt-std-json
//! The reader and the writer of `rt:json` (026 FR-003, FR-005): any bytes are read or refused without a panic, going
//! over a text finds the same error as reading it, and a text written from what was read gives the same text again.

use rt_std_json::{Index, Kind, Reader, SyntaxError, Writer};

/// Checks the input as bytes from outside and as a string of the program.
pub fn fuzz(data: &[u8]) {
    let valid = std::str::from_utf8(data).is_ok();
    assert_eq!(Index::from_bytes(data).is_ok(), valid);
    if !valid {
        return;
    }
    let skipped = index(data).and_then(|index| {
        let mut reader = Reader::new(data, &index);
        reader.skip().and_then(|()| reader.finish())
    });
    match copy(data) {
        Ok(once) => {
            assert_eq!(skipped, Ok(()));
            assert_eq!(copy(&once).as_ref(), Ok(&once));
        }
        Err(e) => {
            assert_eq!(skipped, Err(e));
            assert!(e.at <= data.len());
            let _ = e.line_and_column(data);
        }
    }
}

fn index(text: &[u8]) -> Result<Index, SyntaxError> {
    Index::new(text)
}

/// The text written again from its values.
fn copy(text: &[u8]) -> Result<Vec<u8>, SyntaxError> {
    let index = index(text)?;
    let mut reader = Reader::new(text, &index);
    let mut writer = Writer::new(Vec::new());
    value(&mut reader, &mut writer)?;
    reader.finish()?;
    Ok(writer.finish())
}

fn value(r: &mut Reader<'_>, w: &mut Writer) -> Result<(), SyntaxError> {
    match r.kind()? {
        Kind::Null => {
            r.null()?;
            w.null();
        }
        Kind::Boolean => w.boolean(r.boolean()?),
        Kind::Number => w.f64(r.number()?.to_f64()),
        Kind::String => w.string(&r.string()?),
        Kind::Array => {
            r.array()?;
            w.array();
            while r.element()? {
                value(r, w)?;
            }
            w.end_array();
        }
        Kind::Object => {
            r.object()?;
            w.object();
            while let Some(key) = r.key()? {
                w.key(&key);
                value(r, w)?;
            }
            w.end_object();
        }
    }
    Ok(())
}
