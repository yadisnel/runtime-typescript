//! Asks for `UPSTREAM` with `WORKERS` requests at a time during `SECONDS`, and writes how many answers came in a second.

use std::error::Error;
use std::str::FromStr;
use std::time::{Duration, Instant};

use reqwest::Client;

fn variable<T: FromStr<Err: Error + 'static>>(name: &str) -> Result<T, Box<dyn Error>> {
    Ok(std::env::var(name)?.parse()?)
}

/// The answers of one worker until `end`.
async fn worker(client: Client, upstream: String, end: Instant) -> Result<u64, reqwest::Error> {
    let mut answers = 0;
    while Instant::now() < end {
        client.get(&upstream).send().await?.error_for_status()?.bytes().await?;
        answers += 1;
    }
    Ok(answers)
}

async fn run(upstream: String, workers: u32, seconds: u64) -> Result<(), Box<dyn Error>> {
    let client = Client::builder().http1_only().no_proxy().build()?;
    let begin = Instant::now();
    let end = begin + Duration::from_secs(seconds);
    let tasks: Vec<_> = (0..workers).map(|_| tokio::spawn(worker(client.clone(), upstream.clone(), end))).collect();
    let mut answers = 0;
    for task in tasks {
        answers += task.await??;
    }
    println!("{}", answers as f64 / begin.elapsed().as_secs_f64());
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let runtime =
        tokio::runtime::Builder::new_multi_thread().worker_threads(variable("CORES")?).enable_all().build()?;
    runtime.block_on(run(std::env::var("UPSTREAM")?, variable("WORKERS")?, variable("SECONDS")?))
}
