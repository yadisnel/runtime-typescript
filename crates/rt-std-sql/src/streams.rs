//! What a connection to PostgreSQL does besides its queries: `COPY` in both directions and `LISTEN` (FR-007).

use crate::decode::Plan;
use crate::failure::{Failure, code};
use crate::packed;
use crate::postgres::copy::{self, Rows};
use crate::question::{Outcome, Question};
use crate::server::{Server, Transport, signed};
use crate::value::Mismatch;

/// A `COPY` that sends rows to a table.
#[derive(Debug)]
pub struct CopyIn {
    id: u64,
    kinds: Vec<u32>,
}

/// A `COPY` that gives the rows of a query.
#[derive(Debug)]
pub struct CopyOut {
    id: u64,
    kinds: Vec<u32>,
    names: Vec<String>,
    rows: Rows,
}

impl CopyOut {
    /// The number that [`Server::end`] takes to leave the rows that are still to come.
    #[must_use]
    pub fn cursor(&self) -> i64 {
        signed(self.id)
    }
}

impl<T: Transport> Server<T> {
    /// The names and the types of the columns of a query, which runs without its rows.
    async fn columns_of(&mut self, query: &str) -> Result<(Vec<String>, Vec<u32>), Failure> {
        let query = format!("select * from ({query}\n) as rt_rows limit 0");
        let id = self.session.as_postgres()?.query(&query, Vec::new());
        let pending = self.whole(id).await?;
        pending.end.unwrap_or(Ok((0, None)))?;
        let columns = pending.columns.ok_or_else(Failure::malformed)?;
        Ok((columns.names().into_iter().map(str::to_owned).collect(), columns.kinds()))
    }

    async fn start_copy(&mut self, text: &str) -> Result<u64, Failure> {
        let id = self.session.as_postgres()?.start_copy(text);
        self.until(id, |query| query.takes_data || !query.data.is_empty()).await?;
        if let Some(Some(Err(failure))) = self.queries.get(&id).map(|query| query.end.clone()) {
            self.queries.remove(&id);
            return Err(failure);
        }
        Ok(id)
    }

    /// Starts to send rows to `columns`, a text such as `t (a, b)` that has the names between quotation marks.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub async fn copy_in(&mut self, table: &str, columns: &str) -> Result<CopyIn, Failure> {
        let (_, kinds) = self.columns_of(&format!("select {columns} from {table}")).await?;
        let id = self.start_copy(&format!("copy {table} ({columns}) from stdin (format binary)")).await?;
        self.session.as_postgres()?.copy(&copy::header());
        Ok(CopyIn { id, kinds })
    }

    /// Sends rows, whose values are one after another in `values`.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`], and `ERR_SQL_PARAMETER` for a value that is not of the type of its column.
    pub async fn send_rows(&mut self, to: &CopyIn, values: &[u8]) -> Result<(), Failure> {
        let values = packed::values(values).map_err(|_| Failure::malformed())?;
        if to.kinds.is_empty() || values.len() % to.kinds.len() != 0 {
            return Err(Failure::malformed());
        }
        let mut data = Vec::new();
        for row in values.chunks_exact(to.kinds.len()) {
            let refused = |Mismatch| Failure::new(code::PARAMETER, "a value is not of the type of its column");
            copy::write_row(row, &to.kinds, &mut data).map_err(refused)?;
        }
        self.session.as_postgres()?.copy(&data);
        self.flush().await
    }

    /// Ends the rows and gives how many the table has now, or takes them all back when there is a `reason`.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub async fn end_copy(&mut self, copy_in: CopyIn, reason: Option<&str>) -> Result<i64, Failure> {
        let session = self.session.as_postgres()?;
        if reason.is_none() {
            session.copy(&copy::trailer());
        }
        session.end_copy(reason);
        let end = self.whole(copy_in.id).await?.end;
        let (rows, _) = match (end, reason) {
            // The server says that the client took them back.
            (Some(Err(_)), Some(_)) | (None, _) => (0, None),
            (Some(end), _) => end?,
        };
        Ok(i64::try_from(rows).unwrap_or(i64::MAX))
    }

    /// Starts to read the rows of a query without parameters.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub async fn copy_out(&mut self, question: &Question) -> Result<CopyOut, Failure> {
        if !question.values.is_empty() {
            return Err(Failure::new(code::PARAMETER, "a query of COPY has no parameters"));
        }
        let (names, kinds) = self.columns_of(&question.text).await?;
        let id = self.start_copy(&format!("copy ({}\n) to stdout (format binary)", question.text)).await?;
        Ok(CopyOut { id, kinds, names, rows: Rows::default() })
    }

    /// The next rows of a `COPY`, which are none at its end.
    ///
    /// # Errors
    ///
    /// Those of [`Server::query`].
    pub async fn copied_rows(&mut self, from: &mut CopyOut, fields: &str) -> Result<Outcome, Failure> {
        let fields = packed::fields(fields).map_err(|_| Failure::malformed())?;
        let names: Vec<&str> = from.names.iter().map(String::as_str).collect();
        let plan = Plan::new(fields, &names)?;
        let mut outcome = Outcome::default();
        while outcome.count == 0 {
            let query = self.queries.get_mut(&from.id).ok_or_else(Failure::closed)?;
            let data = std::mem::take(&mut query.data);
            let end = query.end.clone();
            for data in &data {
                from.rows.feed(data);
            }
            let wrong = |Mismatch| Failure::new(code::DECODE, "a row of COPY is not of the types of its columns");
            while let Some(row) = from.rows.next_row(&from.kinds).map_err(wrong)? {
                let values = plan.decode(|at| row.get(at).cloned().ok_or(Mismatch))?;
                for value in &values {
                    packed::put(value, &mut outcome.rows);
                }
                outcome.count += 1;
            }
            if outcome.count == 0
                && let Some(end) = end
            {
                self.queries.remove(&from.id);
                end?;
                break;
            }
            if outcome.count == 0 {
                self.until(from.id, |query| !query.data.is_empty()).await?;
            }
        }
        Ok(outcome)
    }

    /// The next notification of the channels that the connection listens to: its channel and its text.
    ///
    /// # Errors
    ///
    /// A connection that ended.
    pub async fn notified(&mut self) -> Result<(String, String), Failure> {
        loop {
            if let Some(notification) = self.notifications.pop_front() {
                return Ok(notification);
            }
            self.advance().await?;
        }
    }
}
