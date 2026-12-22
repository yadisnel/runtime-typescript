//! crates: rt-std-nats
//! The bytes of a server of NATS (037 FR-005): any of them give events or an error without a panic, and the same ones in
//! pieces of any length. The first byte is the length of the pieces.

use rt_std_nats::client::{Client, Event, Login};
use rt_std_nats::jetstream::{Delivery, published};
use rt_std_nats::kv::Bucket;
use rt_std_nats::pull::Pull;

fn read(data: &[u8], piece: usize) -> Vec<String> {
    let mut client = Client::new("id");
    let mut log = Vec::new();
    let sid = client.subscribe("a.*", None, None).expect("a subscription");
    client.request("svc", &[], b"", 7).expect("a request");
    let bucket = Bucket::new("cfg").expect("a bucket");
    let mut pull = Pull::new(10);
    for bytes in data.chunks(piece) {
        client.feed(bytes);
        loop {
            let event = client.next_event();
            log.push(format!("{event:?}"));
            match event {
                Ok(Some(Event::Hello(_))) => client.login(Login::None, None, false).expect("a login"),
                Ok(Some(Event::Message(from, message, _))) => {
                    assert_eq!(from, sid);
                    pull.take(&message);
                    let _ = (published(&message.payload), bucket.entry(&message.payload));
                    let _ = (message.reply.as_deref().map(Delivery::read), bucket.change(message));
                }
                Ok(Some(_)) => {}
                Ok(None) => {
                    log.pop();
                    break;
                }
                Err(_) => return log,
            }
        }
    }
    log
}

/// Reads the input at once and in pieces.
pub fn fuzz(data: &[u8]) {
    let Some((piece, data)) = data.split_first() else { return };
    assert_eq!(read(data, data.len().max(1)), read(data, usize::from(*piece).max(1)));
}
