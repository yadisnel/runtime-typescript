//! The operations of the buckets, those of a server and those of a folder.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use rt_abi::calls::{Answer, Arguments, Asked, Table};
use rt_std_http::client::Body;

use crate::answer::{Info, Listing};
use crate::calls::Operation;
use crate::error::StorageError;
use crate::local::{Admission, Folder, Reading, Writing};
use crate::pool::away;
use crate::remote::{Remote, next_of};
use crate::s3::{Conditions, Form, Place, PutOptions};
use crate::sending::Sending;
use crate::sigv4::Credentials;
use crate::web::now as time;

/// The bytes of a read of a file.
const CHUNK: usize = 256 << 10;

/// Where the objects are.
#[derive(Clone)]
enum Bucket {
    Remote(Rc<Remote>),
    Local(Folder),
}

enum Upload {
    Remote(Rc<Sending>),
    Local(Box<Writing>),
}

enum Object {
    Remote(Body),
    Local(Reading),
}

/// What the program has open in a core.
#[derive(Default)]
struct Open {
    buckets: Table<Bucket>,
    uploads: Table<Upload>,
    objects: Table<Object>,
    /// The objects with a read that has not ended, and whether the program left them meanwhile.
    reads: BTreeMap<i64, bool>,
}

thread_local! {
    static OPEN: RefCell<Open> = RefCell::default();
}

type Given = Result<Answer, StorageError>;

pub(crate) fn stop() {
    drop(OPEN.take());
}

fn bucket(id: i64) -> Result<Bucket, StorageError> {
    OPEN.with_borrow(|open| open.buckets.get(id).cloned()).ok_or_else(StorageError::closed)
}

fn some(text: String) -> Option<String> {
    Some(text).filter(|text| !text.is_empty())
}

fn pairs(texts: Vec<String>) -> Vec<(String, String)> {
    let mut texts = texts.into_iter();
    std::iter::from_fn(|| Some((texts.next()?, texts.next()?))).collect()
}

/// Runs an operation that never waits.
pub(crate) fn now(operation: Operation, asked: Asked) -> Given {
    let mut given = asked.arguments();
    match operation {
        Operation::OpenRemote => open_remote(&mut given),
        Operation::OpenLocal => {
            let folder = Folder::new(&given.text(), &given.text());
            Ok(kept(|open| open.buckets.add(Bucket::Local(folder))))
        }
        Operation::Put => put(&mut given),
        Operation::Cancel => {
            let upload = OPEN.with_borrow_mut(|open| open.uploads.take(given.number()));
            if let Some(Upload::Remote(sending)) = upload {
                sending.cancel();
            }
            Ok(Answer::default())
        }
        Operation::Leave => {
            let id = given.number();
            let object = OPEN.with_borrow_mut(|open| {
                if let Some(is_left) = open.reads.get_mut(&id) {
                    *is_left = true;
                }
                open.objects.take(id)
            });
            drop(object);
            Ok(Answer::default())
        }
        _ => Err(StorageError::closed()),
    }
}

/// Runs an operation that waits.
pub(crate) async fn serve(operation: Operation, asked: Asked) -> Given {
    let mut given = asked.arguments();
    let id = given.number();
    match operation {
        Operation::Write => write(id, given.data()).await,
        Operation::Finish => finish(id).await,
        Operation::Read => read(id).await,
        Operation::Get => get(bucket(id)?, given).await,
        Operation::Head => head(bucket(id)?, given.text()).await,
        Operation::Delete => delete(bucket(id)?, given.texts()).await,
        Operation::List => list(bucket(id)?, given).await,
        Operation::Copy => copy(bucket(id)?, given.text(), given.text()).await,
        Operation::PresignGet | Operation::PresignPut => presign(bucket(id)?, operation, given).await,
        Operation::PresignPost => presign_post(bucket(id)?, given).await,
        Operation::Admit | Operation::AdmitForm => admit(bucket(id)?, operation, given).await,
        _ => Err(StorageError::closed()),
    }
}

fn kept(add: impl FnOnce(&mut Open) -> i64) -> Answer {
    Answer::of_numbers(vec![OPEN.with_borrow_mut(add)])
}

fn open_remote(given: &mut Arguments) -> Given {
    let force_path_style = match given.number() {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    let place =
        Place { bucket: given.text(), region: some(given.text()), endpoint: some(given.text()), force_path_style };
    let (access_key, secret_key) = (given.text(), given.text());
    let session_token = some(given.text());
    if access_key.is_empty() != secret_key.is_empty() {
        let why = "`accessKeyId` and `secretAccessKey` go together";
        return Err(StorageError::new("ERR_STORAGE_CONFIG", why));
    }
    let keys = (!access_key.is_empty()).then_some(Credentials { access_key, secret_key, session_token });
    let remote = Remote::new(place, keys, |name| std::env::var(name).ok())?;
    Ok(kept(|open| open.buckets.add(Bucket::Remote(remote))))
}

fn put(given: &mut Arguments) -> Given {
    let bucket = bucket(given.number())?;
    let size = given.given();
    let (key, content_type, cache_control) = (given.text(), some(given.text()), some(given.text()));
    let options = PutOptions { content_type, cache_control, metadata: pairs(given.texts()) };
    let upload = match bucket {
        Bucket::Remote(remote) => Upload::Remote(Sending::new(remote, key, options, size)?),
        Bucket::Local(folder) => Upload::Local(Box::new(folder.put(&key, options)?)),
    };
    Ok(kept(|open| open.uploads.add(upload)))
}

fn upload(id: i64) -> Result<Upload, StorageError> {
    OPEN.with_borrow_mut(|open| open.uploads.take(id)).ok_or_else(StorageError::closed)
}

/// Adds bytes to an upload, which is open no more after an error.
async fn write(id: i64, bytes: Vec<u8>) -> Given {
    let upload = match upload(id)? {
        Upload::Remote(sending) => {
            // While it waits the program may cancel it.
            OPEN.with_borrow_mut(|open| open.uploads.put_back(id, Upload::Remote(Rc::clone(&sending))));
            let written = sending.write(&bytes).await;
            if written.is_err() {
                OPEN.with_borrow_mut(|open| open.uploads.take(id));
            }
            return written.map(|()| Answer::default());
        }
        Upload::Local(mut writing) => {
            let written = away(true, move || writing.write(&bytes).map(|()| writing)).await??;
            Upload::Local(written)
        }
    };
    OPEN.with_borrow_mut(|open| open.uploads.put_back(id, upload));
    Ok(Answer::default())
}

async fn finish(id: i64) -> Given {
    let etag = match upload(id)? {
        Upload::Remote(sending) => sending.finish().await?,
        Upload::Local(writing) => away(true, move || writing.finish()).await??,
    };
    Ok(Answer::of_texts(vec![etag]))
}

/// The size and the seconds of the last change, or -1; and the key, the tag, the type, the caching and the metadata.
fn answer_of(info: Info) -> Answer {
    let size = i64::try_from(info.size).unwrap_or(i64::MAX);
    let mut texts =
        vec![info.key, info.etag, info.content_type.unwrap_or_default(), info.cache_control.unwrap_or_default()];
    texts.extend(info.metadata.into_iter().flat_map(|(name, value)| [name, value]));
    Answer { numbers: vec![size, info.last_modified.unwrap_or(-1)], ..Answer::of_texts(texts) }
}

async fn get(bucket: Bucket, mut given: Arguments) -> Given {
    let (first, last) = (given.given(), given.given());
    let key = given.text();
    let range = first.zip(last);
    let found = match bucket {
        Bucket::Remote(remote) => remote.get(&key, range).await?.map(|(info, body)| (info, Object::Remote(body))),
        Bucket::Local(folder) => {
            let found = away(true, move || folder.get(&key, range)).await??;
            found.map(|(info, reading)| (info, Object::Local(reading)))
        }
    };
    let Some((info, object)) = found else { return Ok(Answer::default()) };
    let mut answer = answer_of(info);
    answer.numbers.push(OPEN.with_borrow_mut(|open| open.objects.add(object)));
    Ok(answer)
}

/// A read that has not ended.
struct Read(i64);

impl Read {
    fn of(id: i64) -> Self {
        OPEN.with_borrow_mut(|open| open.reads.insert(id, false));
        Self(id)
    }

    /// Whether the program wants no more of the object.
    fn is_left(&self) -> bool {
        OPEN.with_borrow(|open| open.reads.get(&self.0).copied().unwrap_or(true))
    }
}

impl Drop for Read {
    fn drop(&mut self) {
        OPEN.with_borrow_mut(|open| open.reads.remove(&self.0));
    }
}

/// Gives an object back when a read ends, or lets it go when the read is cancelled or the program left the object.
async fn read(id: i64) -> Given {
    let object = OPEN.with_borrow_mut(|open| open.objects.take(id)).ok_or_else(StorageError::closed)?;
    let running = Read::of(id);
    let (bytes, object) = match object {
        Object::Remote(mut body) => {
            let bytes = next_of(&mut body).await?;
            (bytes, Object::Remote(body))
        }
        Object::Local(mut reading) => {
            let read = move || reading.next(CHUNK).map(|bytes| (bytes, reading));
            let (bytes, reading) = away(true, read).await??;
            (bytes, Object::Local(reading))
        }
    };
    if !bytes.is_empty() && !running.is_left() {
        OPEN.with_borrow_mut(|open| open.objects.put_back(id, object));
    }
    Ok(Answer::of_bytes(bytes))
}

async fn head(bucket: Bucket, key: String) -> Given {
    let found = match bucket {
        Bucket::Remote(remote) => remote.head(&key).await?,
        Bucket::Local(folder) => away(true, move || folder.head(&key)).await??,
    };
    Ok(found.map(answer_of).unwrap_or_default())
}

async fn delete(bucket: Bucket, keys: Vec<String>) -> Given {
    match (bucket, <[String; 1]>::try_from(keys)) {
        (Bucket::Remote(remote), Ok([key])) => remote.delete(key).await?,
        (Bucket::Remote(remote), Err(keys)) => remote.delete_many(&keys).await?,
        (Bucket::Local(folder), keys) => {
            let keys = keys.map_or_else(|keys| keys, Vec::from);
            away(true, move || folder.delete(&keys)).await??;
        }
    }
    Ok(Answer::default())
}

/// The number of objects, and the size and the time of each one; and the token of the next page, the key and the tag of
/// each object and the prefixes.
async fn list(bucket: Bucket, mut given: Arguments) -> Given {
    let (prefix, delimiter, token) = (given.text(), given.text(), some(given.text()));
    let Listing { objects, prefixes, next } = match bucket {
        Bucket::Remote(remote) => remote.list(prefix, delimiter, token).await?,
        Bucket::Local(folder) => away(true, move || folder.list(&prefix, &delimiter, token.as_deref())).await??,
    };
    let mut answer = Answer::of_texts(vec![next.unwrap_or_default()]);
    answer.numbers.push(i64::try_from(objects.len()).unwrap_or(i64::MAX));
    for info in objects {
        answer.numbers.extend([i64::try_from(info.size).unwrap_or(i64::MAX), info.last_modified.unwrap_or(-1)]);
        answer.texts.extend([info.key, info.etag]);
    }
    answer.texts.extend(prefixes);
    Ok(answer)
}

async fn copy(bucket: Bucket, from: String, to: String) -> Given {
    match bucket {
        Bucket::Remote(remote) => remote.copy(from, to).await?,
        Bucket::Local(folder) => away(true, move || folder.copy(&from, &to)).await??,
    }
    Ok(Answer::default())
}

/// The seconds of a time, where one that does not fit is too long as well.
fn seconds(given: &mut Arguments) -> u32 {
    given.given().unwrap_or(u32::MAX)
}

async fn presign(bucket: Bucket, operation: Operation, mut given: Arguments) -> Given {
    let (seconds, size) = (seconds(&mut given), given.given());
    let (key, content_type) = (given.text(), some(given.text()));
    let is_put = operation == Operation::PresignPut;
    let url = match bucket {
        Bucket::Remote(remote) if is_put => remote.presign_put(&key, seconds, content_type.as_deref(), size).await?,
        Bucket::Remote(remote) => remote.presign_get(&key, seconds).await?,
        Bucket::Local(folder) => {
            let method = if is_put { "PUT" } else { "GET" };
            let limits = Admission { content_type, size };
            away(true, move || folder.presign(method, &key, seconds, &limits, time())).await??
        }
    };
    Ok(Answer::of_texts(vec![url]))
}

/// The address, and the name and the value of each field.
async fn presign_post(bucket: Bucket, mut given: Arguments) -> Given {
    let (seconds, max_size) = (seconds(&mut given), given.given());
    let (key, content_type_prefix) = (given.text(), some(given.text()));
    let limits = Conditions { max_size, content_type_prefix };
    let Form { url, fields } = match bucket {
        Bucket::Remote(remote) => remote.presign_post(&key, seconds, &limits).await?,
        Bucket::Local(folder) => away(true, move || folder.presign_post(&key, seconds, &limits, time())).await??,
    };
    let fields = fields.into_iter().flat_map(|(name, value)| [name, value]);
    Ok(Answer::of_texts([url].into_iter().chain(fields).collect()))
}

/// The size, or -1; and the key and the type.
async fn admit(bucket: Bucket, operation: Operation, mut given: Arguments) -> Given {
    let Bucket::Local(folder) = bucket else {
        return Err(StorageError::new("ERR_STORAGE_CONFIG", "the server of the bucket takes its signed addresses"));
    };
    let (first, second, rest) = (given.text(), given.text(), pairs(given.texts()));
    let check = move || {
        if operation == Operation::AdmitForm {
            return folder.admits_form(&first, &second, time());
        }
        folder.admits(&first, &second, &rest, time()).map(|admission| (second, admission))
    };
    let (key, Admission { content_type, size }) = away(true, check).await??;
    let size = size.and_then(|size| i64::try_from(size).ok()).unwrap_or(-1);
    Ok(Answer { numbers: vec![size], ..Answer::of_texts(vec![key, content_type.unwrap_or_default()]) })
}
