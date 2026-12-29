//! The frames that control a connection of HTTP/2 and its streams (RFC 9113, sections 6.3 to 6.9), for
//! [`crate::http2`].

use super::{
    Abuse, ConnError, Connection, DEFAULT_FRAME_SIZE, Event, Frame, LARGEST_FRAME_SIZE, MAX_WINDOW,
    code, flag, frame, kind, setting, u32_at,
};

impl Connection {
    pub(super) fn on_priority(
        &mut self,
        f: &Frame<'_>,
        events: &mut Vec<Event>,
    ) -> Result<(), ConnError> {
        if f.stream == 0 {
            return Err(code::PROTOCOL_ERROR);
        }
        let code = match f.payload.len() {
            5 if u32_at(f.payload) & 0x7fff_ffff != f.stream => return Ok(()),
            // It depends on itself (RFC 7540, section 5.3.1).
            5 => code::PROTOCOL_ERROR,
            _ => code::FRAME_SIZE_ERROR,
        };
        // A stream that is idle cannot be reset (RFC 9113, section 6.4).
        self.unknown(f.stream).map_err(|_| code)?;
        self.reset(f.stream, code, events);
        Ok(())
    }

    pub(super) fn on_reset(
        &mut self,
        f: &Frame<'_>,
        events: &mut Vec<Event>,
    ) -> Result<(), ConnError> {
        if f.payload.len() != 4 {
            return Err(code::FRAME_SIZE_ERROR);
        }
        self.unknown(f.stream)?;
        if self.streams.contains_key(&f.stream) {
            self.budget.spend(Abuse::Resets);
            self.close(f.stream, false);
            events.push(Event::Reset { stream: f.stream, code: u32_at(f.payload) });
        }
        Ok(())
    }

    pub(super) fn on_settings(&mut self, f: &Frame<'_>) -> Result<(), ConnError> {
        if f.stream != 0 {
            return Err(code::PROTOCOL_ERROR);
        }
        if f.flags & flag::ACK != 0 {
            return if f.payload.is_empty() { Ok(()) } else { Err(code::FRAME_SIZE_ERROR) };
        }
        if !f.payload.len().is_multiple_of(6) {
            return Err(code::FRAME_SIZE_ERROR);
        }
        self.got_settings = true;
        for item in f.payload.chunks(6) {
            let (id, v) = (u16::from_be_bytes([item[0], item[1]]), u32_at(&item[2..]));
            match id {
                setting::HEADER_TABLE_SIZE => {
                    self.encoder.set_max_table_size(usize::try_from(v).unwrap_or(usize::MAX));
                }
                setting::ENABLE_PUSH if v > 1 => return Err(code::PROTOCOL_ERROR),
                setting::INITIAL_WINDOW_SIZE => {
                    if i64::from(v) > MAX_WINDOW {
                        return Err(code::FLOW_CONTROL_ERROR);
                    }
                    let delta = i64::from(v) - i64::from(self.peer_window);
                    for s in self.streams.values_mut() {
                        s.send_window += delta;
                        if s.send_window > MAX_WINDOW {
                            return Err(code::FLOW_CONTROL_ERROR);
                        }
                    }
                    self.peer_window = v;
                }
                setting::MAX_FRAME_SIZE => {
                    if !(DEFAULT_FRAME_SIZE..=LARGEST_FRAME_SIZE).contains(&v) {
                        return Err(code::PROTOCOL_ERROR);
                    }
                    self.peer_frame_size = v;
                }
                _ => {}
            }
        }
        frame(&mut self.out, kind::SETTINGS, flag::ACK, 0, &[]);
        self.flush();
        Ok(())
    }

    pub(super) fn on_ping(&mut self, f: &Frame<'_>) -> Result<(), ConnError> {
        if f.stream != 0 {
            return Err(code::PROTOCOL_ERROR);
        }
        if f.payload.len() != 8 {
            return Err(code::FRAME_SIZE_ERROR);
        }
        if f.flags & flag::ACK == 0 {
            frame(&mut self.out, kind::PING, flag::ACK, 0, f.payload);
        }
        Ok(())
    }

    pub(super) fn on_window_update(
        &mut self,
        f: &Frame<'_>,
        events: &mut Vec<Event>,
    ) -> Result<(), ConnError> {
        if f.payload.len() != 4 {
            return Err(code::FRAME_SIZE_ERROR);
        }
        let more = i64::from(u32_at(f.payload) & 0x7fff_ffff);
        if f.stream == 0 {
            if more == 0 {
                return Err(code::PROTOCOL_ERROR);
            }
            self.send_window += more;
            if self.send_window > MAX_WINDOW {
                return Err(code::FLOW_CONTROL_ERROR);
            }
        } else if let Some(s) = self.streams.get_mut(&f.stream) {
            if more == 0 {
                self.reset(f.stream, code::PROTOCOL_ERROR, events);
                return Ok(());
            }
            s.send_window += more;
            if s.send_window > MAX_WINDOW {
                self.reset(f.stream, code::FLOW_CONTROL_ERROR, events);
                return Ok(());
            }
        } else {
            self.unknown(f.stream)?;
        }
        self.flush();
        Ok(())
    }
}
