//! `rt tls status`: the certificate of two files, and what a server left of the one of an authority (032 FR-012).

mod support;

use support::{MANIFEST, Project, Ran};

/// Until 2100, for `shop.example`.
const CERTIFICATE: &str = include_str!("tls/shop.pem");
const FILES: &str = "[tls]\ncert = \"shop.pem\"\nkey = \"shop.key\"\n";
const AUTO: &str =
    "[tls]\nmode = \"auto\"\ndomains = [\"shop.example\"]\nstorage = \"dir:acme\"\nstorage_key = \"KEY\"\n";
const ENDED: &str =
    r#"{"domains":["shop.example"],"issuer":"CN=Test","ends":86400,"attempt":{"at":90000,"error":"no route"}}"#;

fn project(tls: &str) -> Project {
    Project::new(&[
        ("rt.toml", &format!("{MANIFEST}{tls}")),
        ("src/main.ts", ""),
        ("shop.pem", CERTIFICATE),
        ("acme/status.json", ENDED),
    ])
}

#[test]
fn the_certificate_of_the_files_is_read() {
    let ran = project(FILES).rt("tls status");
    let ends = "Fri, 01 Jan 2100 00:00:00 GMT (in ";
    assert!(
        ran.out.starts_with("domains       shop.example\nissuer        CN=shop.example\nends          "),
        "{}",
        ran.out
    );
    assert!(ran.out.contains(ends) && ran.out.ends_with("last attempt  none\n"), "{}", ran.out);
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
}

#[test]
fn a_certificate_that_has_ended_is_a_failure() {
    let project = project(AUTO);
    let expected = "domains       shop.example\nissuer        CN=Test\n\
                    ends          Fri, 02 Jan 1970 00:00:00 GMT (it has ended)\n\
                    last attempt  Fri, 02 Jan 1970 01:00:00 GMT, failed: no route\n";
    assert_eq!(project.rt("tls status"), Ran::new(1, expected, ""));
    assert_eq!(project.rt("tls status --json"), Ran::new(1, &format!("{ENDED}\n"), ""));
}

#[test]
fn a_machine_without_the_project_says_where_the_certificate_is() {
    let place = Project::new(&[("shop.pem", CERTIFICATE), ("acme/status.json", ENDED), ("bad/status.json", "{")]);
    assert_eq!(place.rt("tls status --cert shop.pem").code, 0);
    assert_eq!(place.rt("tls status --storage acme --json"), Ran::new(1, &format!("{ENDED}\n"), ""));
    let wrong = place.rt("tls status --storage bad");
    assert_eq!((wrong.code, wrong.out.as_str()), (1, ""));
    assert!(wrong.err.contains("`bad/status.json` is not what a server writes"), "{}", wrong.err);
    assert!(place.rt("tls status --cert acme/status.json").err.contains("has no certificate"));
    assert_eq!(place.rt("tls status --cert a --storage b").code, 2);
}

#[test]
fn a_server_without_tls_and_a_wrong_command_are_told() {
    let ran = Project::app(&[("src/main.ts", "")]).rt("tls status");
    assert_eq!((ran.code, ran.out.as_str()), (1, ""));
    assert!(ran.err.contains("has no TLS"), "{}", ran.err);
    assert_eq!(project("").rt("tls").code, 2);
    let missing = project("[tls]\nmode = \"auto\"\n").rt("tls status");
    assert!(missing.err.contains("`tls.domains` is missing"), "{}", missing.err);
}
