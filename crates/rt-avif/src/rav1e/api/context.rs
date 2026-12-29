// Copyright (c) 2018-2022, The rav1e contributors. All rights reserved
//
// This source code is subject to the terms of the BSD 2 Clause License and
// the Alliance for Open Media Patent License 1.0. If the BSD 2 Clause License
// was not distributed with this source code in the LICENSE file, you can
// obtain it at www.aomedia.org/license/software. If the Alliance for Open
// Media Patent License 1.0 was not distributed with this source code in the
// PATENTS file, you can obtain it at www.aomedia.org/license/patent.
#![deny(missing_docs)]

use std::fmt;

use crate::rav1e::api::config::*;
use crate::rav1e::api::internal::*;
use crate::rav1e::api::util::*;
use crate::rav1e::frame::*;
use crate::rav1e::util::Pixel;

/// The encoder context.
///
/// Contains the encoding state.
pub struct Context<T: Pixel> {
    pub(crate) inner: ContextInner<T>,
    pub(crate) config: EncoderConfig,
    pub(crate) is_flushing: bool,
}

impl<T: Pixel> Context<T> {
    /// Allocates and returns a new frame.
    ///
    #[inline]
    pub fn new_frame(&self) -> Frame<T> {
        Frame::new(self.config.width, self.config.height, self.config.chroma_sampling)
    }

    /// Sends the frame for encoding.
    ///
    /// This method adds the frame into the frame queue and runs the first passes
    /// of the look-ahead computation.
    ///
    /// Passing `None` is equivalent to calling [`flush`].
    ///
    /// The caller is responsible for padding the invisible portion of the frame,
    /// if multiple references to the frame are held.
    /// Calling [`Plane::pad()`] after filling each plane or equivalent is required.
    ///
    /// # Errors
    ///
    /// If this method is called with a frame after the encoder has been flushed
    /// or the encoder internal limit is hit (`std::i32::MAX` frames) the
    /// [`EncoderStatus::EnoughData`] error is returned.
    ///
    /// [`flush`]: #method.flush
    /// [`EncoderStatus::EnoughData`]: enum.EncoderStatus.html#variant.EnoughData
    #[inline]
    pub fn send_frame<F>(&mut self, frame: F) -> Result<(), EncoderStatus>
    where
        F: IntoFrame<T>,
    {
        let (frame, params) = frame.into();

        if frame.is_none() {
            if self.is_flushing {
                return Ok(());
            }
            self.inner.limit = Some(self.inner.frame_count);
            self.is_flushing = true;
        } else if self.is_flushing || (self.inner.config.still_picture && self.inner.frame_count > 0) {
            return Err(EncoderStatus::EnoughData);
        // The rate control can process at most i32::MAX frames
        } else if self.inner.frame_count == i32::MAX as u64 - 1 {
            self.inner.limit = Some(self.inner.frame_count);
            self.is_flushing = true;
        }

        let inner = &mut self.inner;
        inner.send_frame(frame, params)
    }

    /// Encodes the next frame and returns the encoded data.
    ///
    /// This method is where the main encoding work is done.
    ///
    /// # Errors
    ///
    /// May return `Err(EncoderStatus)`, which should be handled by the caller.
    ///
    /// Encoding a single frame:
    ///
    /// Encoding a sequence of frames:
    ///
    #[inline]
    pub fn receive_packet(&mut self) -> Result<Packet, EncoderStatus> {
        let inner = &mut self.inner;
        inner.receive_packet()
    }

    /// Flushes the encoder.
    ///
    /// Flushing signals the end of the video. After the encoder has been
    /// flushed, no additional frames are accepted.
    ///
    /// # Panics
    ///
    /// Panics if `send_frame` returns an `Err`.
    /// This should never happen when calling it with `None`
    /// and indicates a development error.
    #[inline]
    pub fn flush(&mut self) {
        self.send_frame(None).unwrap();
    }
}

impl<T: Pixel> Context<T> {}

impl<T: Pixel> fmt::Debug for Context<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> std::result::Result<(), fmt::Error> {
        write!(
            f,
            "{{ \
        config: {:?}, \
        is_flushing: {}, \
      }}",
            self.config, self.is_flushing,
        )
    }
}
