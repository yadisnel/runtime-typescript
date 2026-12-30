//! The messages between the cores of compiled code (030 FR-002), on the queues of the engine.

use rt_abi::parcel::Parcel;
use rt_abi::smp_entry::{Host, lost, receive, set_host};

use crate::submit::try_submit_to;
use crate::{CoreId, core_count, core_id, spawn};

/// Gives the messages their host, before the cores start.
pub(crate) fn install() {
    set_host(Host { id: || core_id().0, count: core_count, send });
}

/// What came runs in a turn of its own there: the core may be in one of its program now.
fn send(core: u32, parcel: Parcel) {
    let sent = try_submit_to(CoreId(core), move || {
        spawn(async move { receive(parcel, crate::turns::run_microtasks) });
    });
    spawn(async move {
        if sent.await.is_err() {
            lost(core, crate::turns::run_microtasks);
        }
    });
}
