use std::fmt;

/// Why there is no image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A property that the contract does not have, or that a `span` inside a line does not take.
    Property(String),
    /// A value that its property does not take.
    Value {
        /// The property.
        property: String,
        /// The value.
        value: String,
    },
    /// The font of this family does not read.
    Font(String),
    /// There is text without any font.
    NoFont,
    /// A box or a picture is inside a `span`.
    Nesting,
    /// A picture does not read.
    Picture,
    /// The image has no pixels or has too many.
    Size,
    /// The page of the image is not one element.
    Root,
    /// An element that an image does not draw.
    Tag(String),
    /// The file of a picture is not of the program.
    Source(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Property(name) => write!(f, "a social image does not take the property `{name}` here"),
            Self::Value { property, value } => write!(f, "`{property}` does not take the value `{value}`"),
            Self::Font(family) => write!(f, "the font `{family}` does not read"),
            Self::NoFont => write!(f, "a social image with text needs a font"),
            Self::Nesting => write!(f, "a `span` of a social image has only text and other `span`s"),
            Self::Picture => write!(f, "a picture of a social image does not read"),
            Self::Size => {
                write!(f, "a social image has a width and a height from 1, and at most {} pixels", crate::MOST_PIXELS)
            }
            Self::Root => write!(f, "a social image is one element, with the others inside"),
            Self::Tag(name) => write!(f, "a social image does not draw the element `{name}`"),
            Self::Source(source) => write!(
                f,
                "a social image has pictures that the program imports or of a `data:` address, and `{source}` is neither"
            ),
        }
    }
}

impl std::error::Error for Error {}
