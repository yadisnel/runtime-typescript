//! The operations of `std/postgres/` that wait: `COPY` and `LISTEN` (036 FR-007). They take a connection first, as those of
//! [`crate::calls`].

use rt_abi::calls::{Answer, Arguments};

use crate::calls::of_outcome;
use crate::failure::Failure;
use crate::held::{Held, Remaining};
use crate::question::Question;

/// Takes the names of a table and of its columns as they go in a query, and starts to send rows to them.
const COPY_IN: i64 = 27;
/// Takes the values of some rows, one after another.
const SEND_ROWS: i64 = 28;
/// Takes why the rows go back, or nothing, and gives how many the table has now.
const END_COPY: i64 = 29;
/// Takes a query without parameters, starts to read its rows and gives its cursor, which `END` leaves.
const COPY_OUT: i64 = 30;
/// Takes a cursor of `COPY_OUT` and the fields, and gives the next rows as `QUERY`, which are none at the end.
const COPIED_ROWS: i64 = 31;
/// Gives the channel and the text of the next notification.
const NOTIFIED: i64 = 32;

/// Runs an operation, or gives none when it is not of here.
pub(crate) async fn work(held: Held, operation: i64, given: Arguments) -> (Option<Held>, Result<Answer, Failure>) {
    held.with_server(async |remaining| on_server(remaining, operation, given).await).await
}

async fn on_server(remaining: &mut Remaining, operation: i64, mut given: Arguments) -> Result<Answer, Failure> {
    let Remaining { server, copy_in, copies_out } = remaining;
    let server = server.as_deref_mut().ok_or_else(Failure::closed)?;
    match operation {
        COPY_IN => *copy_in = Some(server.copy_in(&given.text(), &given.text()).await?),
        SEND_ROWS => {
            let to = copy_in.as_ref().ok_or_else(Failure::closed)?;
            server.send_rows(to, &given.data()).await?;
        }
        END_COPY => {
            let to = copy_in.take().ok_or_else(Failure::closed)?;
            let reason = given.text();
            let rows = server.end_copy(to, Some(reason.as_str()).filter(|reason| !reason.is_empty())).await?;
            return Ok(Answer::of_numbers(vec![rows]));
        }
        COPY_OUT => {
            let question = Question { text: given.text(), values: given.data(), ..Question::default() };
            let copy = server.copy_out(&question).await?;
            let id = copy.cursor();
            copies_out.insert(id, copy);
            return Ok(Answer::of_numbers(vec![id]));
        }
        COPIED_ROWS => {
            let from = copies_out.get_mut(&given.number()).ok_or_else(Failure::closed)?;
            return server.copied_rows(from, &given.text()).await.map(of_outcome);
        }
        NOTIFIED => {
            let (channel, text) = server.notified().await?;
            return Ok(Answer::of_texts(vec![channel, text]));
        }
        _ => return Err(Failure::closed()),
    }
    Ok(Answer::default())
}
