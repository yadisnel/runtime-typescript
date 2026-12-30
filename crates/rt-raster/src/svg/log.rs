//! What the readers of SVG say about a drawing with mistakes. Nobody reads it: the mistake is left out of the drawing.

macro_rules! ignored {
    ($($said:tt)*) => {{
        let _ = format_args!($($said)*);
    }};
}

pub(crate) use {ignored as debug, ignored as warn};
