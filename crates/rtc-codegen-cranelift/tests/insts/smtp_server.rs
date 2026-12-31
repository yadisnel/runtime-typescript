//! The server of the programs whose first line is `// @smtp`, which write its port as 2525. It refuses the address
//! `nobody@…`, defers `busy@…`, answers 451 to the messages of `later@…` and lets in only the user `me` with the
//! password `secret`.

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};

/// How the programs write the port of the server.
const WRITTEN: &str = "2525";

fn answer(line: &str) -> &'static str {
    match line {
        "DATA" => "354 go",
        "AUTH PLAIN AG1lAHNlY3JldA==" => "235 welcome",
        _ if line.starts_with("AUTH") => "535 no",
        _ if line.starts_with("EHLO") => "250-mail\r\n250-PIPELINING\r\n250 AUTH PLAIN",
        _ if line.starts_with("RCPT TO:<nobody@") => "550 nobody",
        _ if line.starts_with("RCPT TO:<busy@") => "450 busy",
        _ if line.starts_with("MAIL FROM:<later@") => "451 later",
        _ => "250 ok",
    }
}

fn serve(stream: TcpStream) -> std::io::Result<()> {
    let mut stream = BufReader::new(stream);
    stream.get_mut().write_all(b"220 mail\r\n")?;
    let mut is_content = false;
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let line = line.trim_end();
        if is_content && line != "." {
            continue;
        }
        is_content = line == "DATA";
        stream.get_mut().write_all(format!("{}\r\n", answer(line)).as_bytes())?;
    }
}

/// The program with the port of its server, which starts here, when it asks for one.
pub fn with_server(source: String) -> String {
    if !source.starts_with("// @smtp") {
        return source;
    }
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let stream = stream.expect("a connection");
            // A client may leave in the middle.
            std::thread::spawn(move || drop(serve(stream)));
        }
    });
    source.replace(WRITTEN, &port.to_string())
}
