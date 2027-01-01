// Copyright 2018 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod clippath;
mod converter;
mod filter;
mod image;
mod marker;
mod mask;
mod options;
mod paint_server;
mod shapes;
mod style;
mod svgtree;
mod switch;
mod text;
mod units;
mod use_node;
mod work;

pub use image::{ImageHrefDataResolverFn, ImageHrefResolver, ImageHrefStringResolverFn};
pub use options::{DEFAULT_MAX_DEPTH, Options, Resolvers};
pub use work::Work;

/// List of all errors.
#[derive(Debug)]
pub enum Error {
    /// Only UTF-8 content are supported.
    NotAnUtf8Str,

    /// `svgz` feature is required to parse SVGZ data.
    SvgzFeatureNotEnabled,

    /// Compressed SVG must use the GZip algorithm.
    MalformedGZip,

    /// We do not allow SVGZ data that decompresses to more text than a drawing may have.
    SvgzDecompressionLimitReached,

    /// We do not allow SVG that asks for more [`Work`] than that of 1_000_000 elements.
    ElementsLimitReached,

    /// SVG doesn't have a valid size.
    ///
    /// Occurs when width and/or height are <= 0.
    ///
    /// Also occurs if width, height and viewBox are not set.
    InvalidSize,

    /// Failed to parse an SVG data.
    ParsingFailed(crate::svg::roxmltree::Error),
}

impl From<crate::svg::roxmltree::Error> for Error {
    fn from(e: crate::svg::roxmltree::Error) -> Self {
        Error::ParsingFailed(e)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match *self {
            Error::NotAnUtf8Str => {
                write!(f, "provided data has not an UTF-8 encoding")
            }
            Self::SvgzFeatureNotEnabled => {
                write!(f, "enable svgz cargo feature to decode SVGZ data")
            }
            Error::MalformedGZip => {
                write!(f, "provided data has a malformed GZip content")
            }
            Error::SvgzDecompressionLimitReached => {
                write!(f, "the maximum decompressed SVGZ size has been reached")
            }
            Error::ElementsLimitReached => {
                write!(f, "the maximum number of SVG elements has been reached")
            }
            Error::InvalidSize => {
                write!(f, "SVG has an invalid size")
            }
            Error::ParsingFailed(ref e) => {
                write!(f, "SVG data parsing failed cause {}", e)
            }
        }
    }
}

impl std::error::Error for Error {}

pub(crate) trait OptionLog {
    fn log_none<F: FnOnce()>(self, f: F) -> Self;
}

impl<T> OptionLog for Option<T> {
    #[inline]
    fn log_none<F: FnOnce()>(self, f: F) -> Self {
        self.or_else(|| {
            f();
            None
        })
    }
}

impl crate::svg::usvg::Tree {
    /// Parses `Tree` from an SVG data.
    ///
    /// Can contain an SVG string or a gzip compressed data.
    pub fn from_data(data: &[u8], opt: &Options, resolvers: &Resolvers) -> Result<Self, Error> {
        with_own_work(opt, |opt| Self::data_within(data, opt, resolvers))
    }

    /// The tree of `data` with the work that `opt` still has.
    fn data_within(data: &[u8], opt: &Options, resolvers: &Resolvers) -> Result<Self, Error> {
        if data.starts_with(&[0x1f, 0x8b]) {
            let data = decompress_svgz_with_limit(data, opt.work.bytes_left()).inspect_err(|error| {
                if matches!(error, Error::SvgzDecompressionLimitReached) {
                    opt.work.end();
                }
            })?;
            let text = std::str::from_utf8(&data).map_err(|_| Error::NotAnUtf8Str)?;
            Self::text_within(text, opt, resolvers)
        } else {
            let text = std::str::from_utf8(data).map_err(|_| Error::NotAnUtf8Str)?;
            Self::text_within(text, opt, resolvers)
        }
    }

    /// Similar to the `from_data` method, except that it ignores all `image` elements linking to
    /// external files, as required by the SVG specification when SVG files are loaded
    /// for `<image href="..." />` tags. The tree takes its work from that of `opt`.
    pub fn from_data_nested(data: &[u8], opt: &Options, resolvers: &Resolvers) -> Result<Self, Error> {
        let nested_opt = Options {
            resources_dir: None,
            dpi: opt.dpi,
            font_size: opt.font_size,
            languages: opt.languages.clone(),
            shape_rendering: opt.shape_rendering,
            text_rendering: opt.text_rendering,
            image_rendering: opt.image_rendering,
            default_size: opt.default_size,
            max_depth: opt.max_depth,
            work: opt.work.inside().ok_or(Error::ElementsLimitReached)?,
            ..Options::default()
        };
        let resolve_data = &resolvers.image_href.resolve_data;
        let nested_resolvers = Resolvers {
            image_href: ImageHrefResolver {
                resolve_data: Box::new(move |a, b, c, d| resolve_data(a, b, c, d)),
                // External images should be ignored.
                resolve_string: Box::new(|_, _, _| None),
            },
        };

        Self::data_within(data, &nested_opt, &nested_resolvers)
    }

    /// Parses `Tree` from an SVG string.
    pub fn from_str(text: &str, opt: &Options, resolvers: &Resolvers) -> Result<Self, Error> {
        with_own_work(opt, |opt| Self::text_within(text, opt, resolvers))
    }

    /// The tree of `text` with the work that `opt` still has.
    fn text_within(text: &str, opt: &Options, resolvers: &Resolvers) -> Result<Self, Error> {
        opt.work.spend(Work::of_bytes(text.len()))?;
        let xml_opt = crate::svg::roxmltree::ParsingOptions {
            allow_dtd: true,
            nodes_limit: MOST_XML_NODES,
            ..Default::default()
        };

        // The XML document is no longer needed once `svgtree` is built, so drop it
        // before the conversion to lower the peak memory usage.
        let doc = {
            let xml =
                crate::svg::roxmltree::Document::parse_with_options(text, xml_opt).map_err(Error::ParsingFailed)?;
            svgtree::Document::parse_tree(&xml, opt.style_sheet.as_deref(), opt.max_depth, &opt.work)?
        };

        self::converter::convert_doc(&doc, opt, resolvers)
    }

    /// Parses `Tree` from `rt_raster::svg::roxmltree::Document`.
    pub fn from_xmltree(
        doc: &crate::svg::roxmltree::Document,
        opt: &Options,
        resolvers: &Resolvers,
    ) -> Result<Self, Error> {
        with_own_work(opt, |opt| {
            let doc = svgtree::Document::parse_tree(doc, opt.style_sheet.as_deref(), opt.max_depth, &opt.work)?;
            self::converter::convert_doc(&doc, opt, resolvers)
        })
    }
}

/// The most nodes of the XML of a drawing: elements, texts and comments.
const MOST_XML_NODES: u32 = 2_000_000;

/// Reads a drawing that is in no other. It has all that it asks for, or it is an error: an image inside that had no
/// work left would be missing.
fn with_own_work<T>(opt: &Options, read: impl FnOnce(&Options) -> Result<T, Error>) -> Result<T, Error> {
    let opt = Options { work: Work::new(), ..opt.clone() };
    let drawing = read(&opt)?;
    if opt.work.is_spent() { Err(Error::ElementsLimitReached) } else { Ok(drawing) }
}

/// Decompresses an SVGZ file, with as much text as a drawing may have.
pub fn decompress_svgz(data: &[u8]) -> Result<Vec<u8>, Error> {
    decompress_svgz_with_limit(data, Work::new().bytes_left())
}

fn decompress_svgz_with_limit(data: &[u8], limit: u64) -> Result<Vec<u8>, Error> {
    use rt_deflate::InflateError;
    use rt_deflate::gzip::{GzipDecoder, GzipError};

    let mut decoded = Vec::with_capacity(data.len() * 2);
    let mut decoder = GzipDecoder::with_limit(limit);
    let read = decoder.feed(data, &mut decoded);
    if matches!(read, Err(GzipError::Inflate(InflateError::TooLarge))) {
        return Err(Error::SvgzDecompressionLimitReached);
    }
    read.map_err(|_| Error::MalformedGZip)?;
    if !decoder.at_member_boundary() {
        return Err(Error::MalformedGZip);
    }

    if decoded.len() as u64 > limit {
        return Err(Error::SvgzDecompressionLimitReached);
    }

    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::{Error, decompress_svgz_with_limit};

    fn gzip(data: &[u8]) -> Vec<u8> {
        rt_deflate::gzip::compress(data, 1)
    }

    #[test]
    fn accepts_data_at_the_limit() {
        let decoded = decompress_svgz_with_limit(&gzip(&[0; 1024]), 1024).unwrap();
        assert_eq!(decoded.len(), 1024);
    }

    #[test]
    fn rejects_data_over_the_limit() {
        let result = decompress_svgz_with_limit(&gzip(&[0; 1025]), 1024);
        assert!(matches!(result, Err(Error::SvgzDecompressionLimitReached)));
    }
}
