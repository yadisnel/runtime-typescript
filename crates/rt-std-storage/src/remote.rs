//! The bucket of a server that speaks S3: its requests, sent and answered.

use std::rc::Rc;
use std::time::Duration;

use rt_std_http::client::policy::Policy;
use rt_std_http::client::proxy::Proxies;
use rt_std_http::client::{Body, Client, Content, Head, Options, Request as Sent};
use rt_std_net::NetError;
use rt_std_net::link::{Limit, has_core, sleep};

use crate::answer::{Info, Listing, Refusal, read_copied, read_deleted};
use crate::error::StorageError;
use crate::keys::Keys;
use crate::multipart::{ATTEMPTS, wait};
use crate::pool::away;
use crate::s3::{Bucket, Conditions, Error, Form, MOST_DELETED, Place};
use crate::sigv4::{Credentials, Request};
use crate::web::{Url, now, read_all};

/// How long a request may take, besides the time of its body.
const TIMEOUT: Duration = Duration::from_secs(60);
/// The same for the end of an upload in parts and for a copy: S3 takes minutes for a large object.
const LONG_TIMEOUT: Duration = Duration::from_mins(10);
/// The least bytes that a body has to go on with in each second.
const SLOWEST: usize = 64 << 10;
/// The longest document of an answer: a page of a list has 1,000 keys.
const MOST: usize = 16 << 20;
/// A body with so many bytes is signed out of the core.
const LONG: usize = 256 << 10;

/// The start of an answer that went well, and its body.
pub(crate) struct Given {
    pub head: Head,
    pub body: Body,
}

impl Given {
    /// The value of a header, or an empty text.
    pub fn header(&self, name: &str) -> &str {
        let found = self.head.headers.iter().find(|(known, _)| known.eq_ignore_ascii_case(name));
        found.map_or("", |(_, value)| value)
    }

    /// The whole document.
    pub async fn document(mut self) -> Result<Vec<u8>, Refusal> {
        read_all(&mut self.body, MOST).await.map_err(|error| Refusal::lost(&error))
    }
}

/// A bucket, with its connections of a core.
#[derive(Debug)]
pub struct Remote {
    /// The bucket with keys that sign nothing.
    base: Bucket,
    region: String,
    client: Client,
    keys: Keys,
}

/// Why a request did not go well: before it went, or for its answer.
enum Failure {
    Here(StorageError),
    There(Refusal),
}

impl From<Failure> for StorageError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Here(error) => error,
            Failure::There(refusal) => refusal.into(),
        }
    }
}

fn configured(message: impl std::fmt::Display) -> StorageError {
    StorageError::new("ERR_STORAGE_CONFIG", message.to_string())
}

impl Remote {
    /// A bucket in its place. `read` gives the variables of the environment.
    ///
    /// # Errors
    ///
    /// `ERR_STORAGE_CONFIG` and `ERR_STORAGE_CREDENTIALS`.
    pub fn new(
        mut place: Place,
        given: Option<Credentials>,
        read: impl Fn(&str) -> Option<String>,
    ) -> Result<Rc<Self>, StorageError> {
        let value = |name: &str| read(name).filter(|value| !value.is_empty());
        place.region = place.region.or_else(|| value("AWS_REGION")).or_else(|| value("AWS_DEFAULT_REGION"));
        place.endpoint = place.endpoint.or_else(|| value("AWS_ENDPOINT_URL_S3")).or_else(|| value("AWS_ENDPOINT_URL"));
        let nobody = Credentials { access_key: String::new(), secret_key: String::new(), session_token: None };
        let base = Bucket::new(&place, nobody)?;
        // The server is the one that whoever runs the program chose, so it may be in a private network.
        let policy = Policy { allow_private: true, ..Policy::default() };
        let near = Client::new(Options { policy: policy.clone(), ..Options::default() });
        let proxies = Proxies::from_environment(&read).map_err(configured)?;
        let client = Client::new(Options { policy, proxies, ..Options::default() });
        let region = place.region.unwrap_or_else(|| "us-east-1".to_owned());
        Ok(Rc::new(Self { base, region, client, keys: Keys::new(given, near, read)? }))
    }

    async fn signer(&self, now: i64) -> Result<Bucket, StorageError> {
        Ok(self.base.with_credentials(self.keys.get(now).await?, &self.region))
    }

    async fn send(&self, request: Request) -> Result<(Head, Body), NetError> {
        let url = Url::parse(&request.url()).unwrap_or_else(|| unreachable!("a bucket has a right address"));
        let limit = if is_long(&request) { LONG_TIMEOUT } else { TIMEOUT };
        let limit = limit + Duration::from_secs((request.body.len() / SLOWEST) as u64);
        // The body of an object goes on for as long as the program reads it.
        let is_object = request.method == "GET" && request.query.is_empty();
        let sent = Sent {
            method: request.method.to_owned(),
            is_tls: url.is_tls,
            host: url.host,
            port: url.port,
            path: request.target(),
            headers: request.headers,
            body: Content::Whole(request.body),
            redirected_from: None,
        };
        let whole = (!is_object).then_some(limit);
        Limit::after(Some(limit)).on("request", Box::pin(self.client.send(&sent, whole))).await
    }

    /// Makes a request with the bucket, signs it and sends it once.
    async fn once(
        &self,
        make: impl FnOnce(&Bucket, i64) -> Result<Request, Error> + Send + 'static,
        length: usize,
    ) -> Result<Given, Failure> {
        let now = now();
        let bucket = self.signer(now).await.map_err(Failure::Here)?;
        let ready = away(length >= LONG, move || make(&bucket, now)).await.map_err(Failure::Here)?;
        let request = ready.map_err(|error| Failure::Here(error.into()))?;
        let lost = |error: NetError| Failure::There(Refusal::lost(&error));
        let (head, mut body) = self.send(request).await.map_err(lost)?;
        if (200..300).contains(&head.status) {
            return Ok(Given { head, body });
        }
        let document = read_all(&mut body, MOST).await.map_err(lost)?;
        Err(Failure::There(Refusal::read(head.status, &document)))
    }

    /// Sends the request of an upload once, which says itself when it goes again.
    pub(crate) async fn upload(
        &self,
        make: impl FnOnce(&Bucket, i64) -> Result<Request, Error> + Send + 'static,
        length: usize,
    ) -> Result<Given, Refusal> {
        self.once(make, length).await.map_err(|failure| match failure {
            Failure::There(refusal) => refusal,
            Failure::Here(error) => Refusal { status: 400, code: error.code.to_owned(), message: error.message },
        })
    }

    /// Sends a request again until it goes well or it cannot. The keys may be other ones each time.
    async fn asked(
        &self,
        make: impl Fn(&Bucket, i64) -> Result<Request, Error> + Clone + Send + 'static,
    ) -> Result<Given, Failure> {
        let mut attempts = 1;
        loop {
            match self.once(make.clone(), 0).await {
                Err(Failure::There(refusal)) if refusal.is_transient() && attempts < ATTEMPTS => {
                    attempts += 1;
                    pause(wait(attempts)).await;
                }
                ended => return ended,
            }
        }
    }

    /// An object, or its bytes in `range`, and what reads them; nothing when there is none.
    ///
    /// # Errors
    ///
    /// The one of the key, of the range or of the server.
    pub async fn get(&self, key: &str, range: Option<(u64, u64)>) -> Result<Option<(Info, Body)>, StorageError> {
        let own = key.to_owned();
        let given = existing(self.asked(move |bucket, now| bucket.get(&own, range, now)).await)?;
        Ok(given.map(|given| (info(key, &given.head), given.body)))
    }

    /// What is known of an object; nothing when there is none.
    ///
    /// # Errors
    ///
    /// The one of the key or of the server.
    pub async fn head(&self, key: &str) -> Result<Option<Info>, StorageError> {
        let own = key.to_owned();
        let given = existing(self.asked(move |bucket, now| bucket.head(&own, now)).await)?;
        Ok(given.map(|given| info(key, &given.head)))
    }

    /// Deletes an object, which may be none.
    ///
    /// # Errors
    ///
    /// The one of the key or of the server.
    pub async fn delete(&self, key: String) -> Result<(), StorageError> {
        self.asked(move |bucket, now| bucket.delete(&key, now)).await?;
        Ok(())
    }

    /// Deletes any number of objects.
    ///
    /// # Errors
    ///
    /// The one of the first key that stays, once all of them were asked for.
    pub async fn delete_many(&self, keys: &[String]) -> Result<(), StorageError> {
        let mut first = None;
        for some in keys.chunks(MOST_DELETED) {
            let some = some.to_vec();
            let given = self.asked(move |bucket, now| bucket.delete_many(&some, now)).await?;
            let stays = given.document().await.and_then(|document| read_deleted(&document))?;
            if let Some((key, refusal)) = stays.into_iter().next() {
                let error = StorageError::from(refusal);
                first.get_or_insert_with(|| StorageError::new(error.code, format!("`{key}`: {}", error.message)));
            }
        }
        first.map_or(Ok(()), Err)
    }

    /// A page of a list. `token` is that of the page before.
    ///
    /// # Errors
    ///
    /// The one of the server.
    pub async fn list(
        &self,
        prefix: String,
        delimiter: String,
        token: Option<String>,
    ) -> Result<Listing, StorageError> {
        let list = move |bucket: &Bucket, now| Ok(bucket.list(&prefix, &delimiter, token.as_deref(), now));
        Ok(self.asked(list).await?.document().await.and_then(|document| Listing::read(&document))?)
    }

    /// Copies an object of the bucket.
    ///
    /// # Errors
    ///
    /// The one of the keys or of the server.
    pub async fn copy(&self, from: String, to: String) -> Result<(), StorageError> {
        let given = self.asked(move |bucket, now| bucket.copy(&from, &to, now)).await?;
        given.document().await.and_then(|document| read_copied(&document))?;
        Ok(())
    }

    /// An address to read an object.
    ///
    /// # Errors
    ///
    /// The one of the keys, of the key or of the time.
    pub async fn presign_get(&self, key: &str, seconds: u32) -> Result<String, StorageError> {
        let now = now();
        Ok(self.signer(now).await?.presign_get(key, seconds, now)?)
    }

    /// An address to upload an object.
    ///
    /// # Errors
    ///
    /// The one of the keys, of the key, of the type or of the time.
    pub async fn presign_put(
        &self,
        key: &str,
        seconds: u32,
        content_type: Option<&str>,
        size: Option<u64>,
    ) -> Result<String, StorageError> {
        let now = now();
        Ok(self.signer(now).await?.presign_put(key, seconds, content_type, size, now)?)
    }

    /// A form to upload an object.
    ///
    /// # Errors
    ///
    /// The one of the keys, of the key, of the conditions or of the time.
    pub async fn presign_post(&self, key: &str, seconds: u32, limits: &Conditions) -> Result<Form, StorageError> {
        let now = now();
        Ok(self.signer(now).await?.presign_post(key, seconds, limits, now)?)
    }
}

/// Waits before a request goes again. Where there is no core nobody else could use the time.
pub(crate) async fn pause(millis: u32) {
    if millis > 0 && has_core() {
        sleep(Duration::from_millis(millis.into())).await;
    }
}

/// The next bytes of an object, none at the end. A server that sends nothing for a while has gone.
///
/// # Errors
///
/// The one of the connection.
pub(crate) async fn next_of(body: &mut Body) -> Result<Vec<u8>, StorageError> {
    let read = Limit::after(Some(TIMEOUT)).on("read", body.next()).await;
    read.map_err(|error| Refusal::lost(&error).into())
}

/// Whether the server works on the whole object before it answers.
fn is_long(request: &Request) -> bool {
    let is_copy = request.headers.iter().any(|(name, _)| name == "x-amz-copy-source");
    is_copy || (request.method == "POST" && request.query.iter().any(|(name, _)| name == "uploadId"))
}

fn info(key: &str, head: &Head) -> Info {
    Info::read(key, head.headers.iter().map(|(name, value)| (&**name, &**value)))
}

/// Nothing for an object that is not there. The bucket itself has to be.
fn existing(asked: Result<Given, Failure>) -> Result<Option<Given>, StorageError> {
    match asked {
        Err(Failure::There(refusal)) if refusal.status == 404 && refusal.code != "NoSuchBucket" => Ok(None),
        ended => Ok(Some(ended?)),
    }
}
