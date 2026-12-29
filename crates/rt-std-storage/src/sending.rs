//! An upload to a server: what [`Upload`] asks for, sent while the program gives the rest of the object.

use std::cell::RefCell;
use std::rc::Rc;

use rt_std_net::link::detach;
use rt_std_net::wait::Waiters;

use crate::answer::{Refusal, read_completed, read_upload, unquote};
use crate::error::StorageError;
use crate::multipart::{Action, State, Upload};
use crate::remote::{Given, Remote, pause};
use crate::s3::{Bucket, PutOptions, check_key};

/// An upload that goes on by itself.
#[derive(Debug)]
pub struct Sending {
    to: Rc<Remote>,
    key: String,
    options: PutOptions,
    upload: RefCell<Upload>,
    changes: Waiters,
}

impl Sending {
    /// Starts the upload of an object, whose length may be known.
    ///
    /// # Errors
    ///
    /// The one of the key or of the options.
    pub fn new(to: Rc<Remote>, key: String, options: PutOptions, size: Option<u64>) -> Result<Rc<Self>, StorageError> {
        check_key(&key)?;
        options.headers()?;
        let upload = RefCell::new(Upload::new(size));
        Ok(Rc::new(Self { to, key, options, upload, changes: Waiters::default() }))
    }

    /// Adds bytes, and waits until more of them are wanted.
    ///
    /// # Errors
    ///
    /// The one that ended the upload.
    pub async fn write(self: &Rc<Self>, bytes: &[u8]) -> Result<(), StorageError> {
        self.upload.borrow_mut().write(bytes);
        self.go_on();
        let ready = || (self.upload.borrow().wants_more() || self.ended().is_some()).then_some(());
        self.changes.until(ready).await;
        self.ended().map_or(Ok(()), |ended| ended.map(drop))
    }

    /// Waits for the end of the upload once it has all its bytes, and gives the tag of the object.
    ///
    /// # Errors
    ///
    /// The one that ended the upload.
    pub async fn finish(self: &Rc<Self>) -> Result<String, StorageError> {
        self.upload.borrow_mut().end();
        self.go_on();
        self.changes.until(|| self.ended()).await
    }

    /// Ends an upload that will not have all its bytes.
    pub fn cancel(self: &Rc<Self>) {
        self.upload
            .borrow_mut()
            .cancel(Refusal { message: "the program ended the upload".to_owned(), ..Refusal::default() });
        self.go_on();
    }

    fn ended(&self) -> Option<Result<String, StorageError>> {
        match self.upload.borrow().state() {
            State::Open => None,
            State::Done(tag) => Some(Ok(tag.clone())),
            State::Failed(refusal) => Some(Err(refusal.clone().into())),
        }
    }

    fn go_on(self: &Rc<Self>) {
        let actions = self.upload.borrow_mut().take_actions();
        for action in actions {
            detach(Rc::clone(self).run(action));
        }
        self.changes.wake();
    }

    async fn run(self: Rc<Self>, action: Action) {
        match action {
            Action::Put { body, wait } => {
                pause(wait).await;
                let (key, options, length) = (self.key.clone(), self.options.clone(), body.len());
                let sent = self.to.upload(move |bucket, now| bucket.put(&key, body, &options, now), length).await;
                self.upload.borrow_mut().finished(sent.map(|given| unquote(given.header("etag"))));
            }
            Action::Create { wait } => {
                pause(wait).await;
                let (key, options) = (self.key.clone(), self.options.clone());
                let sent = self.to.upload(move |bucket, now| bucket.create_upload(&key, &options, now), 0).await;
                let created = document(sent).await.and_then(|document| read_upload(&document));
                self.upload.borrow_mut().created(created);
            }
            Action::Part { upload, number, body, wait } => {
                pause(wait).await;
                let (key, length) = (self.key.clone(), body.len());
                let part = move |bucket: &Bucket, now| bucket.upload_part(&key, &upload, number, body, now);
                let sent = self.to.upload(part, length).await;
                self.upload.borrow_mut().uploaded(number, sent.map(|given| given.header("etag").to_owned()));
            }
            Action::Complete { upload, parts, wait } => {
                pause(wait).await;
                let key = self.key.clone();
                let sent =
                    self.to.upload(move |bucket, now| bucket.complete_upload(&key, &upload, &parts, now), 0).await;
                let completed = document(sent).await.and_then(|document| read_completed(&document));
                self.upload.borrow_mut().finished(completed);
            }
            Action::Abort { upload } => {
                let key = self.key.clone();
                // The program has its error already, and the rules of the bucket take away what stays.
                let _ = self.to.upload(move |bucket, now| bucket.abort_upload(&key, &upload, now), 0).await;
            }
        }
        self.go_on();
    }
}

async fn document(sent: Result<Given, Refusal>) -> Result<Vec<u8>, Refusal> {
    sent?.document().await
}
