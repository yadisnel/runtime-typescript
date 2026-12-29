//! The text that a value has as a key of a cache (066 FR-002). Two values have the same one when their types and all that
//! they reach are the same: what one of them has and the other does not is always in it, so no value takes the entry of
//! another. Texts and bigints go by what they say, wherever they are; the other objects go by their place, so an object
//! that is reached twice is not the same as two equal ones.

use std::fmt::Write as _;
use std::ptr::NonNull;

use rt_gc::header::Header;

use super::{Body, Packed, Packing, Parcel, Target};
use crate::clone_entry::Failure;

impl Parcel {
    /// The copy of `object` and of everything it reaches, also of what is in read-only memory.
    ///
    /// # Safety
    ///
    /// As for [`Self::pack`].
    unsafe fn pack_whole(object: NonNull<u8>) -> Result<Self, Failure> {
        // SAFETY: the caller's contract.
        unsafe { Packing { is_whole: true, ..Packing::default() }.parcel(object) }
    }

    /// The key of `object`.
    ///
    /// # Safety
    ///
    /// As for [`Self::pack`].
    pub(crate) unsafe fn key_of(object: NonNull<u8>) -> Result<String, Failure> {
        // SAFETY: the caller's contract.
        Ok(unsafe { Self::pack_whole(object) }?.key())
    }

    /// The bytes that `object` takes with everything it reaches, without what is in read-only memory.
    ///
    /// # Safety
    ///
    /// As for [`Self::pack`].
    pub(crate) unsafe fn size_of(object: NonNull<u8>) -> Result<usize, Failure> {
        // SAFETY: the caller's contract.
        Ok(unsafe { Self::pack(object) }?.objects.iter().map(Packed::size).sum())
    }

    fn key(&self) -> String {
        let mut places = Vec::with_capacity(self.objects.len());
        let mut next = 0_usize;
        for packed in &self.objects {
            places.push(next);
            next += usize::from(packed.leaf().is_none());
        }
        let mut key = String::new();
        self.put_target(self.first, &places, &mut key);
        for packed in self.objects.iter().filter(|packed| packed.leaf().is_none()) {
            let (length, bytes): (i64, &[u8]) = match &packed.body {
                Body::Text(bytes) | Body::Bytes(bytes) => (0, bytes),
                Body::Elements { length, bytes, .. } => (*length, bytes),
                Body::NoElements => (0, &[]),
            };
            let _ = write!(key, "{}[{length}", packed.id);
            put_bytes(bytes, &mut key);
            for (at, target) in &packed.links {
                let _ = write!(key, "@{at}");
                self.put_target(*target, &places, &mut key);
            }
            key.push(']');
        }
        key
    }

    fn put_target(&self, target: Target, places: &[usize], key: &mut String) {
        match target {
            Target::Packed(place) => {
                if let Some(bytes) = self.objects[place].leaf() {
                    let _ = write!(key, "={}", self.objects[place].id);
                    put_bytes(bytes, key);
                } else {
                    let _ = write!(key, "#{}", places[place]);
                }
            }
            Target::Shared(at) => {
                let _ = write!(key, "!{at}");
            }
        }
    }
}

impl Packed {
    /// What a text or a bigint says.
    fn leaf(&self) -> Option<&[u8]> {
        match &self.body {
            Body::Text(bytes) => Some(bytes),
            Body::Bytes(bytes) if self.id == rt_gc::object::kind::BIGINT => Some(bytes),
            _ => None,
        }
    }

    fn size(&self) -> usize {
        let body = match &self.body {
            Body::Text(bytes) | Body::Bytes(bytes) | Body::Elements { bytes, .. } => bytes.len(),
            Body::NoElements => 0,
        };
        size_of::<Header>() + body + self.table.as_ref().map_or(0, |table| table.len())
    }
}

/// Each byte is a character, after how many there are.
fn put_bytes(bytes: &[u8], key: &mut String) {
    let _ = write!(key, ":{}:", bytes.len());
    key.extend(bytes.iter().map(|byte| char::from(*byte)));
}
