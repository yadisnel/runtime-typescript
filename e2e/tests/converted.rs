//! The projects that `rt migrate` converts with their database answer what the original ones did. Each `.answers` file has
//! the requests of a sample and what its program answered with Node and its packages.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use rt_e2e::client::Client;
use rt_e2e::server::Server;
use rt_e2e::toolchain::{Toolchain, copy_folder, done, root};

static TOOLCHAIN: LazyLock<Toolchain> = LazyLock::new(|| Toolchain::install(Path::new(env!("CARGO_TARGET_TMPDIR"))));

/// A request of a sample and its answer.
struct Asked<'t> {
    method: &'t str,
    path: &'t str,
    body: &'t str,
    status: u16,
    answer: &'t str,
}

/// The parts of a line, between tabs.
fn asked(line: &str) -> Asked<'_> {
    let parts: Vec<&str> = line.split('\t').collect();
    let [method, path, body, status, answer] = parts.as_slice() else { panic!("a line with other parts: {line}") };
    Asked { method, path, body, status: status.parse().expect("a status"), answer }
}

fn samples() -> PathBuf {
    root().join("crates/rt-migrate/tests/express")
}

/// The sample `name` converted into a project of its own.
fn converted(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("converted").join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("a folder");
    copy_folder(&samples().join(name), &folder.join(name));
    done(TOOLCHAIN.rt().args(["migrate", name, "--from", "express", "--out", "made"]).current_dir(&folder));
    let project = folder.join("made");
    // The tables of the original were there before it started.
    let manifest = fs::read_to_string(project.join("rt.toml")).expect("the manifest");
    assert!(manifest.contains("\n[database]\n"), "{manifest}");
    let manifest = manifest.replace("\n[database]\n", "\n[database]\nmigrate = true\n");
    fs::write(project.join("rt.toml"), manifest).expect("written");
    project
}

/// Converts, checks, builds and runs a sample, and asks it all that the original one was asked.
fn answers_alike(name: &str) {
    let project = converted(name);
    for command in [&["sql", "prepare"][..], &["check"], &["build"]] {
        done(TOOLCHAIN.rt().args(command).current_dir(&project));
    }
    let executable = project.join("dist/made");
    let server = Server::run(Command::new(&executable).current_dir(&project), &[]);
    let lines = fs::read_to_string(samples().join(format!("{name}.answers"))).expect("the answers of the original");
    let mut wrong = Vec::new();
    for line in lines.lines() {
        let own = asked(line);
        let mut client = Client::connect(server.address);
        let (method, path, body) = (own.method, own.path, own.body);
        let length = body.len();
        client.send(
            format!(
                "{method} {path} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\ncontent-type: \
                 application/json\r\ncontent-length: {length}\r\n\r\n{body}"
            )
            .as_bytes(),
        );
        let given = client.answer();
        if (given.status, given.body.as_str()) != (own.status, own.answer) {
            wrong.push(format!(
                "{method} {path} {body}\n  {} {}\n  {} {}",
                own.status, own.answer, given.status, given.body
            ));
        }
    }
    assert!(
        lines.lines().count() > 0 && wrong.is_empty(),
        "{name}: the original and the converted\n{}",
        wrong.join("\n")
    );
}

#[test]
fn a_program_with_drizzle_and_zod_answers_alike() {
    answers_alike("library");
}

#[test]
fn a_program_with_prisma_answers_alike() {
    answers_alike("tasks");
}
