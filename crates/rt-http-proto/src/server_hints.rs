//! `103 Early Hints` (RFC 8297): what the page of a request needs, which goes before its answer.

use super::{Conn, Progress, Wire};
use crate::fields::{bytes_of_text, is_field_value};

const LINK: &str = "link";

impl Conn {
    /// Tells the client of request `id` the `links` of its page, each one the value of a `Link` field. A client of
    /// HTTP/1.0 is not told, nor one whose answer has begun.
    pub fn hint(&mut self, id: u32, links: &[String]) {
        let links: Vec<&str> =
            links.iter().map(String::as_str).filter(|link| is_field_value(link)).collect();
        if links.is_empty() {
            return;
        }
        self.with_h2(|h2| {
            h2.hint(id, LINK, &links);
            Ok(())
        });
        let Wire::Http1(h1) = &mut self.wire else { return };
        let is_waiting =
            |slot: &&mut super::Slot| slot.progress == Progress::Waiting && !slot.asked.http10;
        let Some(slot) = h1.slots.get_mut(&id).filter(is_waiting) else { return };
        slot.output.push(b"HTTP/1.1 103 Early Hints\r\n".to_vec());
        for link in links {
            slot.output.push(bytes_of_text(format!("{LINK}: {link}\r\n")));
        }
        slot.output.push(b"\r\n".to_vec());
        // No answer ends here, so the connection does not either.
        h1.flush(&mut self.out);
    }
}

#[cfg(test)]
#[path = "server_hints_tests.rs"]
mod tests;
