//! The application of `examples/techempower` with axum and `tokio-postgres`, with a thread for each core.

use std::error::Error;
use std::fmt::Write as _;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use deadpool_postgres::{Manager, ManagerConfig, Pool, RecyclingMethod};
use futures_util::future::try_join_all;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio_postgres::{NoTls, Row};

const CONNECTIONS_PER_CORE: usize = 10;
const ROWS: i32 = 10_000;
const MOST: u32 = 500;
const WORLD: &str = "select id, randomnumber from world where id = $1";
const SAVE: &str = "update world set randomnumber = $1 where id = $2";
const FORTUNES: &str = "select id, message from fortune";
const PAGE: &str =
    "<!DOCTYPE html><html><head><title>Fortunes</title></head><body><table><tr><th>id</th><th>message</th></tr>";

struct Failure(Box<dyn Error + Send + Sync>);

impl<E: Into<Box<dyn Error + Send + Sync>>> From<E> for Failure {
    fn from(error: E) -> Self {
        Self(error.into())
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        eprintln!("{}", self.0);
        (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
    }
}

#[derive(Serialize)]
struct Message {
    message: &'static str,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct World {
    id: i32,
    random_number: i32,
}

#[derive(Deserialize)]
struct Asked {
    queries: Option<String>,
}

impl Asked {
    fn count(&self) -> u32 {
        self.queries.as_deref().and_then(|text| text.parse().ok()).unwrap_or(1).clamp(1, MOST)
    }
}

fn chance() -> i32 {
    fastrand::i32(1..=ROWS)
}

async fn world(pool: &Pool) -> Result<World, Failure> {
    let client = pool.get().await?;
    let statement = client.prepare_cached(WORLD).await?;
    let row = client.query_one(&statement, &[&chance()]).await?;
    Ok(World { id: row.get(0), random_number: row.get(1) })
}

async fn worlds(pool: &Pool, count: u32) -> Result<Vec<World>, Failure> {
    try_join_all((0..count).map(|_| world(pool))).await
}

async fn db(State(pool): State<Pool>) -> Result<Json<World>, Failure> {
    Ok(Json(world(&pool).await?))
}

async fn queries(State(pool): State<Pool>, Query(asked): Query<Asked>) -> Result<Json<Vec<World>>, Failure> {
    Ok(Json(worlds(&pool, asked.count()).await?))
}

async fn updates(State(pool): State<Pool>, Query(asked): Query<Asked>) -> Result<Json<Vec<World>>, Failure> {
    let read = worlds(&pool, asked.count()).await?;
    let changed: Vec<World> = read.into_iter().map(|row| World { random_number: chance(), ..row }).collect();
    let mut sorted = changed.clone();
    sorted.sort_unstable_by_key(|row| row.id);
    let mut client = pool.get().await?;
    let transaction = client.transaction().await?;
    let statement = transaction.prepare_cached(SAVE).await?;
    for row in &sorted {
        transaction.execute(&statement, &[&row.random_number, &row.id]).await?;
    }
    transaction.commit().await?;
    Ok(Json(changed))
}

fn escape(out: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(character),
        }
    }
}

async fn fortunes(State(pool): State<Pool>) -> Result<Html<String>, Failure> {
    let client = pool.get().await?;
    let statement = client.prepare_cached(FORTUNES).await?;
    let rows: Vec<Row> = client.query(&statement, &[]).await?;
    let mut all: Vec<(i32, &str)> = rows.iter().map(|row| (row.get(0), row.get(1))).collect();
    all.push((0, "Additional fortune added at request time."));
    all.sort_unstable_by_key(|(_, message)| *message);
    let mut page = String::from(PAGE);
    for (id, message) in all {
        write!(page, "<tr><td>{id}</td><td>")?;
        escape(&mut page, message);
        page.push_str("</td></tr>");
    }
    page.push_str("</table></body></html>");
    Ok(Html(page))
}

fn pool(cores: usize) -> Result<Pool, Box<dyn Error>> {
    // Without a database, only the addresses that need it fail.
    let address = std::env::var("DATABASE_URL").unwrap_or_else(|_| "postgres://localhost".to_owned());
    let config = ManagerConfig { recycling_method: RecyclingMethod::Fast };
    let manager = Manager::from_config(address.parse()?, NoTls, config);
    Ok(Pool::builder(manager).max_size(cores * CONNECTIONS_PER_CORE).build()?)
}

async fn serve(cores: usize) -> Result<(), Box<dyn Error>> {
    let app = Router::new()
        .route("/plaintext", get(|| async { "Hello, World!" }))
        .route("/json", get(|| async { Json(Message { message: "Hello, World!" }) }))
        .route("/db", get(db))
        .route("/queries", get(queries))
        .route("/updates", get(updates))
        .route("/fortunes", get(fortunes))
        .with_state(pool(cores)?);
    let listener = TcpListener::bind(("0.0.0.0", std::env::var("PORT")?.parse()?)).await?;
    let mut end = signal(SignalKind::terminate())?;
    tokio::select! {
        _ = end.recv() => {}
        _ = async { axum::serve(listener, app).await } => {}
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let cores = std::env::var("CORES")?.parse()?;
    tokio::runtime::Builder::new_multi_thread().worker_threads(cores).enable_all().build()?.block_on(serve(cores))
}
