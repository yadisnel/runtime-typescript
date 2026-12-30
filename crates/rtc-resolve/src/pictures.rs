//! The part of the head of a page that the icons and the social images of its folders give (068 FR-002, FR-005).

use std::fmt::Write as _;

use crate::entries::extension;
use crate::graph::Graph;
use crate::pages::{Given, Head};
use crate::router::{Router, line};

/// An icon of the site.
#[derive(Clone, Debug)]
pub(crate) struct Icon {
    module: usize,
    is_apple: bool,
    /// The sizes of its images; none when the module of the file says its only one.
    sizes: Option<String>,
}

/// What a folder adds to the head.
#[derive(Clone, Debug)]
pub(crate) enum Pictures {
    Icons(Vec<Icon>),
    /// The image that the file of the router `at` draws, for the pages below `pattern`.
    Image {
        at: usize,
        pattern: String,
        has_size: bool,
    },
}

impl Icon {
    pub fn of(graph: &Graph, module: usize) -> Self {
        let own = &graph.modules[module];
        let sizes = match extension(&own.path) {
            Some("svg") => Some("any".to_owned()),
            Some("ico") => Some(sizes(&own.source)),
            _ => None,
        };
        Self { module, is_apple: own.path.ends_with("/apple-icon.png"), sizes }
    }

    /// The object of `Metadata.icons`, whose file the router imports as `name`.
    fn written(&self, name: &str) -> String {
        let rel = if self.is_apple { "rel: \"apple-touch-icon\", " } else { "" };
        let sizes = match &self.sizes {
            Some(sizes) if sizes.is_empty() => String::new(),
            Some(sizes) => format!(", sizes: {sizes:?}"),
            None => format!(", sizes: `${{{name}.width}}x${{{name}.height}}`"),
        };
        format!("{{ {rel}url: {name}.url, type: {name}.type{sizes} }}")
    }
}

/// The sizes of the images of a file `.ico`, as the attribute `sizes` has them; empty when it has no images.
fn sizes(file: &[u8]) -> String {
    const HEADER: usize = 6;
    const ENTRY: usize = 16;
    let count = file.get(4..HEADER).map_or(0, |bytes| usize::from(bytes[0]) | usize::from(bytes[1]) << 8);
    // A side of 256 pixels does not fit in its byte, which is zero.
    let side = |byte: u8| if byte == 0 { 256 } else { u16::from(byte) };
    let entries = file.get(HEADER..).unwrap_or_default().as_chunks::<ENTRY>().0.iter().take(count);
    let all: Vec<String> = entries.map(|entry| format!("{}x{}", side(entry[0]), side(entry[1]))).collect();
    all.join(" ")
}

impl Head {
    pub fn of_icons(icons: Vec<Icon>) -> Self {
        Self::of_pictures(Pictures::Icons(icons))
    }

    pub fn of_image(at: usize, pattern: &str, has_size: bool) -> Self {
        let pattern = format!("{}/opengraph-image.png", pattern.trim_end_matches('/'));
        Self::of_pictures(Pictures::Image { at, pattern, has_size })
    }

    /// Imports the icons of the cover `number`.
    pub fn import_icons(&self, router: &mut Router, number: usize) {
        let Some(Pictures::Icons(icons)) = &self.pictures else { return };
        for (place, icon) in icons.iter().enumerate() {
            let specifier = format!("rt:icon/{number}/{place}");
            line(&mut router.text, format_args!("import ICON${number}_{place} from {specifier:?};"));
            router.modules.push((specifier, icon.module));
        }
    }

    /// Writes the step that gives the pictures. The page of an error may have none of the parameters of an image.
    pub fn write_pictures(&self, router: &mut Router, number: usize, given: Given<'_>) {
        match &self.pictures {
            Some(Pictures::Icons(icons)) => {
                let icons = icons.iter().enumerate();
                let icons: Vec<String> =
                    icons.map(|(place, icon)| icon.written(&format!("ICON${number}_{place}"))).collect();
                let _ = write!(router.text, "() => ({{ icons: [{}] }}), ", icons.join(", "));
            }
            Some(Pictures::Image { at, pattern, has_size }) if given.parameters.is_some() => {
                let size = if *has_size { format!(", SIZE${at}") } else { String::new() };
                let _ = write!(router.text, "() => pictured({pattern:?}, values{size}), ");
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sizes;

    #[test]
    fn an_icon_file_has_the_sizes_of_its_images() {
        let mut file = vec![0, 0, 1, 0, 2, 0];
        for side in [16, 0] {
            file.extend([side, side]);
            file.extend([0; 14]);
        }
        assert_eq!(sizes(&file), "16x16 256x256");
        assert_eq!((sizes(&file[..30]), sizes(b"")), ("16x16".to_owned(), String::new()));
    }
}
