//! The text that a value has as a key of a cache. Two values have the same one when their types and all that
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
        unsafe { Packing::new(true).parcel(object) }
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
            next += usize::from(!packed.is_leaf());
        }
        let mut key = String::new();
        self.put_target(self.first, &places, &mut key);
        for packed in self.objects.iter().filter(|packed| !packed.is_leaf()) {
            let length = if let Body::Elements { length, .. } = packed.body { length } else { 0 };
            let _ = write!(key, "{}[{length}", packed.id);
            put_bytes(&self.bytes[packed.bytes.clone()], &mut key);
            for (at, target) in &self.links[packed.links.clone()] {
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
                let packed = &self.objects[place];
                if packed.is_leaf() {
                    let _ = write!(key, "={}", packed.id);
                    put_bytes(&self.bytes[packed.bytes.clone()], key);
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
    /// Whether it is a text or a bigint, which goes by what it says.
    fn is_leaf(&self) -> bool {
        match self.body {
            Body::Text => true,
            Body::Bytes => self.id == rt_gc::object::kind::BIGINT,
            _ => false,
        }
    }

    fn size(&self) -> usize {
        size_of::<Header>() + self.bytes.len() + self.table.as_ref().map_or(0, ExactSizeIterator::len)
    }
}

/// Each byte is a character, after how many there are.
fn put_bytes(bytes: &[u8], key: &mut String) {
    let _ = write!(key, ":{}:", bytes.len());
    key.extend(bytes.iter().map(|byte| char::from(*byte)));
}
