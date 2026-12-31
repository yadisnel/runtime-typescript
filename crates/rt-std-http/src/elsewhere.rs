//! The answers of the server to the requests that a rewrite sends to another one.

use std::future::poll_fn;
use std::rc::Rc;

use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;
use rt_runtime::{requests, spawn};

use crate::connection::{Asking, Shared};
use crate::fetch_bridge::{Answered, Apart, Clock, without_program};
use crate::forward::{self, Asker};
use crate::message::{HOST, SCHEME};
use crate::routing::Target;
use crate::sender::Client;
use crate::sending::Sending;

/// Who asked with `request`, which came to `address`.
fn asker(request: &Request, client: &Client, address: &str) -> Asker {
    let host = request.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case(HOST));
    let host = client.host.as_deref().or(host.map(|(_, host)| host.as_str()));
    let host = host.filter(|host| !host.is_empty()).unwrap_or(address);
    let scheme = client.scheme.unwrap_or(SCHEME);
    Asker { address: client.address.to_string(), scheme: scheme.to_owned(), host: host.to_owned() }
}

/// The answer of `target` to the request of `client`, which counts as one that runs until its body ends.
pub(crate) async fn answer(
    target: &Target,
    request: Request,
    client: &Client,
    shared: &Shared,
    asking: Asking,
) -> Answered {
    let limits = &shared.options.limits;
    let Asking { running, since_ms, upload, .. } = asking;
    let path = request.target.split('?').next().unwrap_or_default();
    let _under_way = requests::begin(&format!("{} {path}", request.method));
    let mut clock = Clock::default();
    let late = poll_fn(|context| {
        clock.poll_late(context, || since_ms.get().saturating_add(limits.request_ms), || shared.now_ms())
    });
    let arriving = upload.map(|upload| (upload, usize::try_from(limits.bodies.body).unwrap_or(usize::MAX)));
    let asker = asker(&request, client, &shared.host);
    let place = (target, shared.options.routing.denied.as_slice());
    match forward::send(place, request, arriving, &asker, late).await {
        Ok((response, body)) => {
            // It is of no request of the program.
            let sending = Rc::new(Sending::new(0));
            let given = Rc::clone(&sending);
            spawn(async move {
                let _running = running;
                forward::pass(body, &given).await;
            });
            Answered { apart: Some(Apart::Stream(sending)), is_elsewhere: true, ..without_program(response) }
        }
        Err(status) => without_program(Response::problem(status)),
    }
}
