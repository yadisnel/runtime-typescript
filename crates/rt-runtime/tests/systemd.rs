//! What the process tells whoever started it.

use std::os::unix::net::UnixDatagram;
use std::time::Duration;

use rt_runtime::systemd::{READY, STOPPING, main_is, notify, period, send};

#[test]
fn the_state_goes_to_the_socket() {
    let path = std::env::temp_dir().join(format!("rt-notify-{}", std::process::id()));
    let socket = UnixDatagram::bind(&path).expect("a socket");
    let address = path.to_str().expect("a text");
    send(address, READY).expect("sent");
    send(address, &main_is(7)).expect("sent");
    send(address, STOPPING).expect("sent");
    let mut buffer = [0; 64];
    for expected in ["READY=1", "MAINPID=7", "STOPPING=1"] {
        let length = socket.recv(&mut buffer).expect("a state");
        assert_eq!(&buffer[..length], expected.as_bytes());
    }
    std::fs::remove_file(&path).expect("removed");
    assert!(send(address, READY).is_err());
    assert!(send("@rt-nobody-is-here", READY).is_err());
    // Without the variable there is nobody to tell.
    notify(READY);
}

#[test]
fn the_sign_of_life_comes_twice_in_the_time_of_systemd() {
    let with = |limit: Option<&'static str>, pid: Option<&'static str>| {
        let variable = move |name: &str| if name == "WATCHDOG_USEC" { limit } else { pid };
        period(|name| variable(name).map(str::to_owned), Some(7))
    };
    assert_eq!(with(Some("3000001"), None), Some(Duration::from_micros(1_500_001)));
    assert_eq!(with(Some("2000000"), Some("7")), Some(Duration::from_secs(1)));
    for (limit, pid) in
        [(None, None), (Some("0"), None), (Some("x"), None), (Some("5"), Some("8")), (Some("5"), Some(""))]
    {
        assert_eq!(with(limit, pid), None, "{limit:?} {pid:?}");
    }
    // The environment of a process that took the place of another does not name it.
    let of_another = |name: &str| Some(if name == "WATCHDOG_USEC" { "2000000" } else { "8" }.to_owned());
    assert_eq!(period(of_another, None), Some(Duration::from_secs(1)));
}
