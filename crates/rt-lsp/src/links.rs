//! The paths of the editor when a folder or a file is a link: the project is read by the path after links, and the
//! editor has to hear of each file by the one it knows.

use std::collections::BTreeMap;
use std::path::Path;

use crate::uri;

/// The path the editor gives to some files and folders, by their path after links.
#[derive(Clone, Debug, Default)]
pub struct Links(BTreeMap<String, String>);

impl Links {
    /// Adds a document that the editor knows by `given`, in a project whose folder is `folder` after links: the other
    /// files of the folder are linked in the same way.
    pub fn add(&mut self, real: &str, given: &str, folder: &Path) {
        if real == given {
            return;
        }
        self.0.insert(real.to_owned(), given.to_owned());
        let inside = Path::new(real).strip_prefix(folder).ok();
        let outer = inside.and_then(|inside| Path::new(given).ancestors().nth(inside.components().count()));
        if let (Some(outer), Some(folder), Some(inside)) = (outer, folder.to_str(), inside)
            && outer.join(inside) == Path::new(given)
        {
            self.0.insert(folder.to_owned(), outer.to_string_lossy().into_owned());
        }
    }

    /// The URI of a file, by the path the editor knows.
    #[must_use]
    pub fn uri(&self, path: &str) -> String {
        let known = Path::new(path).ancestors().find_map(|above| {
            let given = self.0.get(above.to_str()?)?;
            let inside = Path::new(path).strip_prefix(above).ok()?;
            let whole = if inside.as_os_str().is_empty() { given.into() } else { Path::new(given).join(inside) };
            Some(whole.to_string_lossy().into_owned())
        });
        uri::of(known.as_deref().unwrap_or(path))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Links;

    #[test]
    fn a_file_beside_a_linked_one_has_the_folder_of_the_editor() {
        let mut links = Links::default();
        links.add("/private/var/app/src/main.ts", "/var/app/src/main.ts", Path::new("/private/var/app"));
        assert_eq!(links.uri("/private/var/app/src/other.ts"), "file:///var/app/src/other.ts");
        assert_eq!(links.uri("/private/var/app/src/main.ts"), "file:///var/app/src/main.ts");
        assert_eq!(links.uri("/private/var/apple.ts"), "file:///private/var/apple.ts");
    }

    #[test]
    fn a_linked_file_says_nothing_of_its_folder() {
        let mut links = Links::default();
        links.add("/app/src/main.ts", "/other/entry.ts", Path::new("/app"));
        assert_eq!(links.uri("/app/src/main.ts"), "file:///other/entry.ts");
        assert_eq!(links.uri("/app/src/one.ts"), "file:///app/src/one.ts");
    }
}
