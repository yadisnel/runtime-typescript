//! The bucket of a folder, for development and tests. An object is a file of `data/` with its bytes, whose name
//! no other one has, and a file of `objects/` that says what the object is and is put in its place at once. So whoever
//! reads an object while another one takes its key has a whole one.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _, Seek as _, SeekFrom, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::PathBuf;
use std::time::Duration;

use rt_crypto::{HashAlgorithm, Sha256, sha256};
use rt_json_core::{Object, Value, parse, to_string};
use rt_std_crypto::constant_time_equal;
use rt_std_encoding::base64;
use rt_std_net::link::random;

use crate::answer::{Info, Listing};
use crate::error::StorageError;
use crate::s3::{Conditions, Error, Form, PutOptions, check_expiry, check_key};
use crate::sigv4::{encode, hex};
use crate::web::now;

/// The keys of a page of a list, as in S3.
const PAGE: usize = 1000;
/// How many times an object is read again when another one took its place meanwhile.
const TRIES: usize = 8;
/// A file of an upload that nobody ended is taken away after so long.
const ABANDONED: Duration = Duration::from_hours(24);

/// The bucket of a folder.
#[derive(Clone, Debug)]
pub struct Folder {
    root: PathBuf,
    /// The path of the server where [`Folder::admits`] is asked, without a slash at its end.
    url: String,
}

/// An upload to a folder.
#[derive(Debug)]
pub struct Writing {
    folder: Folder,
    key: String,
    options: PutOptions,
    name: String,
    file: File,
    digest: Sha256,
    size: u64,
}

/// The bytes that are left of an object.
#[derive(Debug)]
pub struct Reading {
    file: File,
    left: u64,
}

/// What an object is, and the name of its file.
struct Record {
    info: Info,
    file: String,
}

fn random_name() -> Result<String, StorageError> {
    let bytes = random::<16>().map_err(|error| StorageError::new("ERR_STORAGE_FILE", error.message))?;
    Ok(hex(&bytes))
}

fn is_absent(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
}

/// What a missing file is not an error of.
fn unless_absent<T>(ended: io::Result<T>) -> io::Result<Option<T>> {
    match ended {
        Err(error) if is_absent(&error) => Ok(None),
        ended => ended.map(Some),
    }
}

impl Record {
    fn text(&self) -> String {
        let mut metadata = Object::new();
        for (name, value) in &self.info.metadata {
            metadata.insert(name, value.as_str());
        }
        let mut record = Object::new();
        record.insert("key", self.info.key.as_str());
        record.insert("size", i64::try_from(self.info.size).unwrap_or(i64::MAX));
        record.insert("etag", self.info.etag.as_str());
        record.insert("lastModified", self.info.last_modified.unwrap_or_default());
        for (name, value) in [("contentType", &self.info.content_type), ("cacheControl", &self.info.cache_control)] {
            if let Some(value) = value {
                record.insert(name, value.as_str());
            }
        }
        record.insert("metadata", Value::Object(metadata));
        record.insert("file", self.file.as_str());
        to_string(&Value::Object(record)).unwrap_or_default()
    }

    fn read(text: &[u8]) -> Option<Self> {
        let value = parse(text).ok()?;
        let field = |name: &str| value.get(name).and_then(Value::as_str).map(str::to_owned);
        let metadata = value.get("metadata")?.as_object()?.iter();
        let info = Info {
            key: field("key")?,
            size: value.get("size")?.as_u64()?,
            etag: field("etag")?,
            last_modified: value.get("lastModified")?.as_i64(),
            content_type: field("contentType"),
            cache_control: field("cacheControl"),
            metadata: metadata
                .filter_map(|(name, value)| Some((name.to_owned(), value.as_str()?.to_owned())))
                .collect(),
        };
        Some(Self { info, file: field("file")? })
    }
}

/// What a signed address or a form lets somebody do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Admission {
    /// The type that the object has to have, or how it starts for a form.
    pub content_type: Option<String>,
    /// The size that the object has to have, or the largest one for a form.
    pub size: Option<u64>,
}

fn refused(why: &str) -> StorageError {
    StorageError::new("ERR_STORAGE_SIGNATURE", why)
}

impl Folder {
    /// The bucket of the folder `root`, which is made with the first object. Its signed addresses start with `url`.
    #[must_use]
    pub fn new(root: &str, url: &str) -> Self {
        Self { root: root.into(), url: url.trim_end_matches('/').to_owned() }
    }

    fn data(&self, name: &str) -> PathBuf {
        self.root.join("data").join(name)
    }

    /// The file that says what the object is. Its name is a digest, so any key has one.
    fn record_path(&self, key: &str) -> PathBuf {
        self.root.join("objects").join(hex(&sha256(key.as_bytes())))
    }

    fn record(&self, key: &str) -> Result<Option<Record>, StorageError> {
        check_key(key)?;
        let text = unless_absent(fs::read(self.record_path(key)))?;
        Ok(text.and_then(|text| Record::read(&text)))
    }

    /// Lets nobody else change the records of the folder, in this process or in another one, while what it gives is open.
    /// Two uploads of a key would otherwise take away the same file of before, and leave that of the first of them.
    fn alone(&self) -> io::Result<File> {
        let file = OpenOptions::new().write(true).create(true).truncate(false).open(self.root.join("lock"))?;
        file.lock()?;
        Ok(file)
    }

    /// Puts the record of an object in its place, and takes away the file of the object that was there.
    fn place(&self, record: &Record) -> Result<(), StorageError> {
        let named = self.alone().map_err(StorageError::from).and_then(|alone| Ok((alone, self.name(record)?)));
        let (_alone, before) = named.inspect_err(|_| {
            // No object has the file. What went wrong first is what the program hears.
            let _ = fs::remove_file(self.data(&record.file));
        })?;
        if let Some(before) = before {
            unless_absent(fs::remove_file(self.data(&before.file)))?;
        }
        Ok(())
    }

    /// Writes the record that gives a file to a key, and says the one that the key had.
    fn name(&self, record: &Record) -> Result<Option<Record>, StorageError> {
        let before = self.record(&record.info.key)?;
        fs::create_dir_all(self.root.join("objects"))?;
        let draft = self.data(&(random_name()? + ".record"));
        fs::write(&draft, record.text())?;
        fs::rename(&draft, self.record_path(&record.info.key))?;
        Ok(before)
    }

    /// Starts an upload.
    ///
    /// # Errors
    ///
    /// The one of the key, of the options or of the system.
    pub fn put(&self, key: &str, options: PutOptions) -> Result<Writing, StorageError> {
        check_key(key)?;
        options.headers()?;
        fs::create_dir_all(self.root.join("data"))?;
        self.tidy()?;
        let name = random_name()?;
        let file = File::create_new(self.data(&(name.clone() + ".part")))?;
        Ok(Writing { folder: self.clone(), key: key.to_owned(), options, name, file, digest: Sha256::new(), size: 0 })
    }

    /// Takes away the files of the uploads that ended with their program.
    fn tidy(&self) -> io::Result<()> {
        for entry in fs::read_dir(self.root.join("data"))? {
            let entry = entry?;
            let is_draft = entry.path().extension().is_some_and(|end| end == "part" || end == "record");
            let age = || entry.metadata().ok()?.modified().ok()?.elapsed().ok();
            if is_draft && age().is_some_and(|age| age > ABANDONED) {
                unless_absent(fs::remove_file(entry.path()))?;
            }
        }
        Ok(())
    }

    /// An object, or its bytes in `range`, and what reads them; nothing when there is none.
    ///
    /// # Errors
    ///
    /// The one of the key, of the range or of the system.
    pub fn get(&self, key: &str, range: Option<(u64, u64)>) -> Result<Option<(Info, Reading)>, StorageError> {
        for _ in 0..TRIES {
            let Some(record) = self.record(key)? else { return Ok(None) };
            let Some(mut file) = unless_absent(File::open(self.data(&record.file)))? else { continue };
            let size = record.info.size;
            let (first, last) = range.unwrap_or((0, u64::MAX));
            if last < first {
                return Err(Error::Range.into());
            }
            if range.is_some() && first >= size {
                return Err(StorageError::new("ERR_STORAGE_OPTIONS", "the range starts after the end of the object"));
            }
            file.seek(SeekFrom::Start(first))?;
            let left = last.saturating_add(1).min(size) - first;
            return Ok(Some((record.info, Reading { file, left })));
        }
        Err(StorageError::new("ERR_STORAGE_FILE", "the object changes too often to be read"))
    }

    /// What is known of an object; nothing when there is none.
    ///
    /// # Errors
    ///
    /// The one of the key or of the system.
    pub fn head(&self, key: &str) -> Result<Option<Info>, StorageError> {
        Ok(self.record(key)?.map(|record| record.info))
    }

    /// Deletes objects, which may be none.
    ///
    /// # Errors
    ///
    /// The one of the keys or of the system.
    pub fn delete(&self, keys: &[String]) -> Result<(), StorageError> {
        keys.iter().try_for_each(|key| check_key(key))?;
        // Without the folder there is nothing to delete.
        let Some(_alone) = unless_absent(self.alone())? else { return Ok(()) };
        for key in keys {
            if let Some(record) = self.record(key)? {
                unless_absent(fs::remove_file(self.record_path(key)))?;
                unless_absent(fs::remove_file(self.data(&record.file)))?;
            }
        }
        Ok(())
    }

    /// A page of a list. `token` is that of the page before.
    ///
    /// # Errors
    ///
    /// The one of the system.
    pub fn list(&self, prefix: &str, delimiter: &str, token: Option<&str>) -> Result<Listing, StorageError> {
        let mut objects = Vec::new();
        let Some(folder) = unless_absent(fs::read_dir(self.root.join("objects")))? else {
            return Ok(Listing::default());
        };
        for entry in folder {
            let text = unless_absent(fs::read(entry?.path()))?;
            objects.extend(text.and_then(|text| Record::read(&text)).map(|record| record.info));
        }
        objects.retain(|info| info.key.starts_with(prefix));
        objects.sort_by(|one, other| one.key.cmp(&other.key));
        let mut listing = Listing::default();
        let mut last = None;
        for info in objects {
            let rest = &info.key[prefix.len()..];
            let cut = if delimiter.is_empty() { None } else { rest.find(delimiter) };
            let name = cut.map_or(&*info.key, |at| &info.key[..prefix.len() + at + delimiter.len()]).to_owned();
            if token.is_some_and(|token| *name <= *token) || last.as_ref() == Some(&name) {
                continue;
            }
            if listing.objects.len() + listing.prefixes.len() == PAGE {
                listing.next = last;
                break;
            }
            last = Some(name.clone());
            if cut.is_some() {
                listing.prefixes.push(name);
            } else {
                listing.objects.push(Info { content_type: None, cache_control: None, metadata: Vec::new(), ..info });
            }
        }
        Ok(listing)
    }

    /// Copies an object.
    ///
    /// # Errors
    ///
    /// The one of the keys or of the system, and `ERR_STORAGE_NOT_FOUND`.
    pub fn copy(&self, from: &str, to: &str) -> Result<(), StorageError> {
        check_key(to)?;
        for _ in 0..TRIES {
            let Some(record) = self.record(from)? else {
                return Err(StorageError::new("ERR_STORAGE_NOT_FOUND", format!("there is no object `{from}`")));
            };
            let name = random_name()?;
            // The next uploads take away a copy that did not end.
            let draft = self.data(&(name.clone() + ".part"));
            if unless_absent(fs::copy(self.data(&record.file), &draft))?.is_some() {
                fs::rename(draft, self.data(&name))?;
                let info = Info { key: to.to_owned(), last_modified: Some(now()), ..record.info };
                return self.place(&Record { info, file: name });
            }
        }
        Err(StorageError::new("ERR_STORAGE_FILE", "the object changes too often to be copied"))
    }

    /// The secret that signs, which every core and every start of the program shares.
    fn secret(&self) -> Result<Vec<u8>, StorageError> {
        let path = self.root.join("secret");
        if let Some(secret) = unless_absent(fs::read(&path))? {
            return Ok(secret);
        }
        fs::create_dir_all(self.root.join("data"))?;
        let draft = self.data(&(random_name()? + ".part"));
        let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&draft)?;
        file.write_all((random_name()? + &random_name()?).as_bytes())?;
        // The first one that links it wins, and the others read it.
        let linked = fs::hard_link(&draft, &path);
        fs::remove_file(&draft)?;
        match linked {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error.into()),
            _ => Ok(fs::read(&path)?),
        }
    }

    fn signature(&self, text: &str) -> Result<String, StorageError> {
        Ok(hex(HashAlgorithm::Sha256.hmac(&self.secret()?, text.as_bytes()).as_ref()))
    }

    /// An address where the server of the program takes `method` for `seconds`, with the type and the size that go here.
    ///
    /// # Errors
    ///
    /// The one of the key, of the time or of the system.
    pub fn presign(
        &self,
        method: &str,
        key: &str,
        seconds: u32,
        limits: &Admission,
        now: i64,
    ) -> Result<String, StorageError> {
        check_key(key)?;
        check_expiry(seconds)?;
        let mut query = vec![("expires", (now + i64::from(seconds)).to_string())];
        query.extend(limits.content_type.clone().map(|content_type| ("type", content_type)));
        query.extend(limits.size.map(|size| ("size", size.to_string())));
        let signature = self.signature(&canonical(method, key, &query))?;
        query.push(("signature", signature));
        let query: Vec<String> = query.iter().map(|(name, value)| format!("{name}={}", encode(value, false))).collect();
        Ok(format!("{}/{}?{}", self.url, encode(key, true), query.join("&")))
    }

    /// A form to upload an object to the server of the program for `seconds`.
    ///
    /// # Errors
    ///
    /// The one of the key, of the time or of the system.
    pub fn presign_post(&self, key: &str, seconds: u32, limits: &Conditions, now: i64) -> Result<Form, StorageError> {
        check_key(key)?;
        check_expiry(seconds)?;
        let mut policy = Object::new();
        policy.insert("key", key);
        policy.insert("expires", now + i64::from(seconds));
        if let Some(size) = limits.max_size {
            policy.insert("maxSize", i64::try_from(size).unwrap_or(i64::MAX));
        }
        if let Some(prefix) = &limits.content_type_prefix {
            policy.insert("typePrefix", prefix.as_str());
        }
        let text = to_string(&Value::Object(policy)).unwrap_or_default();
        let policy: String = base64::encode(text.as_bytes(), true, false).into_iter().map(char::from).collect();
        let signature = self.signature(&policy)?;
        let fields = [("key", key.to_owned()), ("policy", policy), ("signature", signature)];
        let fields = fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect();
        Ok(Form { url: format!("{}/", self.url), fields })
    }

    /// Checks a request to a signed address, by its method, its key and the names and the values of its query.
    ///
    /// # Errors
    ///
    /// `ERR_STORAGE_SIGNATURE`, or the one of the system.
    pub fn admits(
        &self,
        method: &str,
        key: &str,
        query: &[(String, String)],
        now: i64,
    ) -> Result<Admission, StorageError> {
        let value = |name: &str| query.iter().find(|(known, _)| known == name).map(|(_, value)| value.as_str());
        let signed: Vec<(&str, String)> =
            ["expires", "type", "size"].into_iter().filter_map(|name| Some((name, value(name)?.to_owned()))).collect();
        self.check(&canonical(method, key, &signed), value("signature"))?;
        check_time(value("expires").and_then(|end| end.parse().ok()), now)?;
        Ok(Admission {
            content_type: value("type").map(str::to_owned),
            size: value("size").and_then(|size| size.parse().ok()),
        })
    }

    /// Checks a form by its policy and its signature, and gives the key of the object too.
    ///
    /// # Errors
    ///
    /// `ERR_STORAGE_SIGNATURE`, or the one of the system.
    pub fn admits_form(&self, policy: &str, signature: &str, now: i64) -> Result<(String, Admission), StorageError> {
        self.check(policy, Some(signature))?;
        let wrong = || refused("the policy of the form cannot be read");
        let options = base64::Options { url: true, strict: true };
        let text = base64::decode(policy.as_bytes(), options).map_err(|_| wrong())?;
        let value = parse(&text).map_err(|_| wrong())?;
        check_time(value.get("expires").and_then(Value::as_i64), now)?;
        let text = |name: &str| value.get(name).and_then(Value::as_str).map(str::to_owned);
        let size = value.get("maxSize").and_then(Value::as_u64);
        Ok((text("key").ok_or_else(wrong)?, Admission { content_type: text("typePrefix"), size }))
    }

    fn check(&self, text: &str, signature: Option<&str>) -> Result<(), StorageError> {
        let right = self.signature(text)?;
        let is_right = signature.is_some_and(|given| constant_time_equal(right.as_bytes(), given.as_bytes()));
        if is_right { Ok(()) } else { Err(refused("the signature of the address is not right")) }
    }
}

fn check_time(end: Option<i64>, now: i64) -> Result<(), StorageError> {
    if end.is_some_and(|end| now < end) { Ok(()) } else { Err(refused("the time of the signed address is over")) }
}

/// The text that is signed. A line has no other lines inside, because its values are encoded.
fn canonical(method: &str, key: &str, query: &[(&str, String)]) -> String {
    let query = query.iter().map(|(name, value)| format!("{name}={}", encode(value, false)));
    let lines: Vec<String> = [method.to_owned(), encode(key, false)].into_iter().chain(query).collect();
    lines.join("\n")
}

impl Writing {
    /// Adds bytes to the object.
    ///
    /// # Errors
    ///
    /// The one of the system.
    pub fn write(&mut self, bytes: &[u8]) -> Result<(), StorageError> {
        self.file.write_all(bytes)?;
        self.digest.update(bytes);
        self.size += bytes.len() as u64;
        Ok(())
    }

    fn draft(&self) -> PathBuf {
        self.folder.data(&(self.name.clone() + ".part"))
    }

    /// Puts the object in its place and gives its tag.
    ///
    /// # Errors
    ///
    /// The one of the system.
    pub fn finish(mut self) -> Result<String, StorageError> {
        fs::rename(self.draft(), self.folder.data(&self.name))?;
        let etag = hex(&std::mem::take(&mut self.digest).finalize()[..16]);
        let lower = |(name, value): (String, String)| (name.to_ascii_lowercase(), value);
        let options = std::mem::take(&mut self.options);
        let info = Info {
            key: std::mem::take(&mut self.key),
            size: self.size,
            etag: etag.clone(),
            last_modified: Some(now()),
            content_type: options.content_type,
            cache_control: options.cache_control,
            metadata: options.metadata.into_iter().map(lower).collect(),
        };
        let record = Record { info, file: self.name.clone() };
        self.folder.place(&record)?;
        Ok(etag)
    }
}

/// An upload that did not end leaves nothing.
impl Drop for Writing {
    fn drop(&mut self) {
        // The next uploads take it away when this one cannot.
        let _ = fs::remove_file(self.draft());
    }
}

impl Reading {
    /// The next `most` bytes at most; none at the end.
    ///
    /// # Errors
    ///
    /// The one of the system.
    pub fn next(&mut self, most: usize) -> Result<Vec<u8>, StorageError> {
        let length = usize::try_from(self.left).unwrap_or(usize::MAX).min(most);
        let mut bytes = vec![0; length];
        let read = self.file.read(&mut bytes)?;
        if read == 0 && length > 0 {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
        }
        bytes.truncate(read);
        self.left -= read as u64;
        Ok(bytes)
    }
}
