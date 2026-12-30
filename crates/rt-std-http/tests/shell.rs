//! The shells of the pages with holes, as a client gets them.

use rt_std_assets::pages::Page;
use rt_std_http::compress::{After, feed};
use rt_std_http::shell::{Open, open};
use rt_std_http::stills::made;
use rt_std_web::compress::{Decoder, Format};

const REST: [&str; 2] = ["<template id=\"t0\"><p>a cart</p></template>", "<script>$rs(0)</script>"];

fn page() -> Page {
    let html = format!("<ul>{}</ul>", "<li>a book of the shop</li>".repeat(300));
    made(&html, "m4rk", vec![(":holes".to_owned(), "1 0:.1".to_owned())])
}

fn opened(page: &Page, accepted: &str) -> Open {
    open(page, &[("accept-encoding".to_owned(), accepted.to_owned())])
}

#[test]
fn a_client_reads_the_shell_before_the_rest_comes() {
    let page = page();
    for (name, format) in [("br", Format::Brotli), ("gzip", Format::Gzip)] {
        let Open { bytes, encoding, encoder } = opened(&page, name);
        assert_eq!(encoding, Some(name));
        assert!(bytes.len() < page.plain.len() / 10, "{name}: {}", bytes.len());
        let (mut decoder, mut plain) = (Decoder::new(format), Vec::new());
        decoder.feed(&bytes, &mut plain).expect("valid bytes");
        assert_eq!(plain, page.plain.as_ref(), "{name}");
        let mut whole = page.plain.to_vec();
        for piece in REST {
            whole.extend_from_slice(piece.as_bytes());
            decoder.feed(&feed(encoder, piece.as_bytes(), After::Flush), &mut plain).expect("valid bytes");
            assert_eq!(plain, whole, "{name}");
        }
        decoder.feed(&feed(encoder, b"", After::End), &mut plain).expect("valid bytes");
        decoder.finish().expect("the end");
        assert_eq!(plain, whole, "{name}");
    }
}

#[test]
fn a_client_that_takes_no_coding_gets_the_text() {
    let page = page();
    assert_eq!(opened(&page, "identity"), Open { bytes: page.plain.to_vec(), encoding: None, encoder: 0 });
}

#[test]
fn each_answer_has_its_own_encoder() {
    let page = page();
    let (first, second) = (opened(&page, "br"), opened(&page, "br"));
    assert_eq!(first.bytes, second.bytes);
    assert_ne!(first.encoder, second.encoder);
}
