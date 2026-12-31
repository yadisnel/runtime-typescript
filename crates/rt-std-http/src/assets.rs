//! The assets of a program: the server answers their requests without the program, with the bytes of
//! the executable or with the files of the folder beside it, which each core opens once.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::File;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;
use rt_std_assets::embedded::Assets;
use rt_std_assets::serve::{Answer, Body, answer};

use crate::stored::{Selection, Stored, selection};

const INTERNAL_SERVER_ERROR: u16 = 500;
/// The first status of an error.
const BAD_REQUEST: u16 = 400;

/// The assets that a server has.
#[derive(Clone, Debug, Default)]
pub struct ServedAssets {
    assets: Option<Assets<'static>>,
    folder: PathBuf,
    /// The files that are open, by their names.
    open: Rc<RefCell<HashMap<String, Arc<File>>>>,
}

/// The bytes of a file that are the body of an answer.
#[derive(Clone, Debug)]
pub struct FileBody {
    /// The file.
    pub file: Arc<File>,
    /// The first one.
    pub first: u64,
    /// How many there are.
    pub length: u64,
}

/// Writes in `response`, whose body has `length` bytes, the ones that `request` gets, and gives the first and how many
/// they are; nothing when it gets none.
fn selected(response: &mut Response, request: &Request, length: u64) -> Option<(u64, u64)> {
    let tag = response.headers.iter().find(|(name, _)| name == "etag").map_or("", |(_, tag)| tag);
    // An asset has no date: its address says which one it is.
    let selection = selection(&request.method, &request.headers, Stored { length, tag, modified: None }, 0);
    let range = selection.content_range(length).map(|range| ("content-range".to_owned(), range));
    let part = match selection {
        Selection::Whole => Some((0, length)),
        Selection::Part(first, count) => Some((first, count)),
        Selection::Same | Selection::Changed | Selection::Outside => {
            *response = Response::problem(selection.status());
            None
        }
    };
    response.status = selection.status();
    response.headers.push(("accept-ranges".to_owned(), "bytes".to_owned()));
    response.headers.extend(range);
    part
}

impl ServedAssets {
    /// Those of `section`, the section `.rt_assets` of the executable, whose large files are in `folder`. A program
    /// without the section has none.
    #[must_use]
    pub fn new(section: &'static [u8], folder: PathBuf) -> Self {
        Self { assets: Assets::of(section), folder, open: Rc::default() }
    }

    /// The answer to `request`, whose path in the application is `path`, or nothing when it is not for an asset.
    #[must_use]
    pub fn answer(&self, path: &str, request: &Request) -> Option<(Response, Option<FileBody>)> {
        let path = path.split('?').next().unwrap_or_default();
        let Answer { status, headers, body } =
            answer(self.assets.as_ref()?, (&request.method, path), &request.headers)?;
        let headers = headers.into_iter().map(|(name, value)| (name.to_owned(), value));
        if status >= BAD_REQUEST {
            let mut problem = Response::problem(status);
            problem.headers.extend(headers);
            return Some((problem, None));
        }
        let mut response = Response { status, headers: headers.collect(), body: Vec::new() };
        let length = match &body {
            Body::Empty => return Some((response, None)),
            Body::Held(bytes) => bytes.len() as u64,
            Body::File(_, length) => u64::from(*length),
        };
        let part = selected(&mut response, request, length);
        let Some((first, count)) = part else { return Some((response, None)) };
        match body {
            Body::Empty => {}
            Body::Held(bytes) => {
                let first = usize::try_from(first).unwrap_or(bytes.len());
                let count = usize::try_from(count).unwrap_or(bytes.len());
                response.body = bytes.iter().skip(first).take(count).copied().collect();
            }
            Body::File(name, _) => {
                let Some(file) = self.file(&name) else {
                    return Some((Response::problem(INTERNAL_SERVER_ERROR), None));
                };
                return Some((response, Some(FileBody { file, first, length: count })));
            }
        }
        Some((response, None))
    }

    /// The file `name` of the folder. Its name comes from the section, so it is one of the build.
    fn file(&self, name: &str) -> Option<Arc<File>> {
        if let Some(file) = self.open.borrow().get(name) {
            return Some(Arc::clone(file));
        }
        let path = self.folder.join(name);
        match File::open(&path) {
            Ok(file) => {
                let file = Arc::new(file);
                self.open.borrow_mut().insert(name.to_owned(), Arc::clone(&file));
                Some(file)
            }
            Err(error) => {
                rt_abi::console_entry::complain(&format!(
                    "error: the asset `{}` cannot be read: {error}",
                    path.display()
                ));
                None
            }
        }
    }
}
