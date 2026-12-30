//! The files that a program serves: their names, their variants, where they go and how they are read.

use rt_std_assets::embedded::{Asset, Assets, Content, HEADER};
use rtc_assets::manifest::{address, manifest};
use rtc_assets::output::{Output, hashed, unhashed};
use rtc_assets::section::{Embed, beside, section};

fn text(name: &str, length: usize) -> Output {
    Output::new(name, "a { b: c }\n".repeat(length).into_bytes())
}

#[test]
fn a_name_changes_with_the_bytes() {
    // The first digits of the BLAKE3 of nothing are af1349b9.
    assert_eq!(hashed("logo.png", b""), "logo.af1349b9.png");
    assert_eq!(hashed("a b\u{f1}.min.css", b""), "a-b-.min.af1349b9.css");
    assert_eq!(hashed("LICENSE", b""), "LICENSE.af1349b9");
    assert_eq!(hashed(".env", b""), ".env.af1349b9");
    assert_ne!(hashed("logo.png", b"a"), hashed("logo.png", b"b"));
}

#[test]
fn a_name_without_its_hash_is_the_same_for_all_the_bytes() {
    for file in ["logo.png", "site.min.css", "LICENSE", ".env", "deadbeef.js", "deadbeef.cafe0123.js"] {
        assert_eq!(unhashed(&hashed(file, b"a")), file);
    }
    assert_eq!(["plain.js", "deadbeef"].map(unhashed), ["plain.js", "deadbeef"]);
}

#[test]
fn only_what_gets_smaller_has_variants() {
    let sheet = text("a.CSS", 100);
    assert_eq!(sheet.media_type, "text/css; charset=utf-8");
    let gzip = sheet.gzip.as_deref().expect("a gzip variant");
    let brotli = sheet.brotli.as_deref().expect("a brotli variant");
    assert_eq!(rt_deflate::gzip::decompress(gzip).expect("a gzip stream"), sheet.plain);
    assert_eq!(rt_brotli::decompress(brotli, 1 << 20).expect("a brotli stream"), sheet.plain);
    let short = Output::new("a.css", b"a".to_vec());
    assert_eq!((short.gzip, short.brotli), (None, None));
    let image = text("a.png", 100);
    assert_eq!((image.media_type, image.gzip, image.brotli), ("image/png", None, None));
    assert_eq!(text("a", 100).media_type, "application/octet-stream");
    // The same file for `rt dev`, which has no time to lose.
    assert_eq!(Output::whole("a.CSS", sheet.plain.clone()), Output { gzip: None, brotli: None, ..sheet });
}

#[test]
fn the_section_gives_back_each_asset() {
    let outputs = [text("b.css", 100), text("a.png", 3), text("c.css", 300), text("b.css", 100)];
    let bytes = section(&outputs, Embed::UpTo(2000)).expect("a small section");
    let assets = Assets::of(&bytes).expect("a section");
    assert_eq!((assets.len(), assets.is_empty()), (3, false));
    for output in &outputs[..2] {
        let expected = Asset {
            name: &output.name,
            media_type: output.media_type,
            plain: Content::Held(&output.plain),
            gzip: output.gzip.as_deref().map(Content::Held),
            brotli: output.brotli.as_deref().map(Content::Held),
        };
        assert_eq!(assets.find(&output.name), Some(expected));
    }
    let large = assets.find(&outputs[2].name).expect("the one of the folder");
    let size = |bytes: &[u8]| Content::OnDisk(u32::try_from(bytes.len()).expect("a small file"));
    assert_eq!(large.plain, size(&outputs[2].plain));
    assert_eq!(large.gzip, outputs[2].gzip.as_deref().map(size));
    assert_eq!(large.brotli, outputs[2].brotli.as_deref().map(size));
    for name in ["", "b.css", "zzz"] {
        assert_eq!(assets.find(name), None);
    }
    assert_eq!(assets.at(3), None);
}

#[test]
fn the_setting_says_what_the_executable_has() {
    let outputs = [text("a.css", 100), text("b.png", 1)];
    let names = |embed| beside(&outputs, embed).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    let (css, png) = (&outputs[0].name, &outputs[1].name);
    assert_eq!(names(Embed::All), [""; 0]);
    assert_eq!(names(Embed::UpTo(11)), [css.clone(), format!("{css}.gz"), format!("{css}.br")]);
    assert_eq!(names(Embed::None), [css.clone(), format!("{css}.gz"), format!("{css}.br"), png.clone()]);
    let on_disk = beside(&outputs, Embed::None);
    assert_eq!(on_disk[3].1, outputs[1].plain);
}

#[test]
fn a_section_that_is_broken_gives_nothing() {
    let bytes = section(&[text("a.css", 10)], Embed::All).expect("a small section");
    for length in 0..bytes.len() {
        // Without its end the index may still be there, and the asset is not.
        if let Some(assets) = Assets::of(&bytes[..length]) {
            assert_eq!(assets.at(0).filter(|asset| asset.brotli.is_some()), None, "{length}");
        }
    }
    for place in 0..HEADER {
        let mut other = bytes.clone();
        other[place] ^= 0x80;
        assert!(Assets::of(&other).is_none(), "{place}");
    }
    let empty = section(&[], Embed::All).expect("a small section");
    assert!(Assets::of(&empty).expect("a section").is_empty());
}

#[test]
fn the_manifest_lists_what_goes_to_the_cdn() {
    assert_eq!(address("a.1.css", ""), "/_a/a.1.css");
    assert_eq!(address("a.1.css", "https://cdn.example/x/"), "https://cdn.example/x/_a/a.1.css");
    let outputs = [Output::new("b.png", Vec::new()), Output::new("a.txt", b"a".to_vec())];
    let name = &outputs[1].name;
    let expected = format!(
        "{{\n  \"files\": [\n    {{ \"file\": \"{name}\", \"url\": \"https://c.example/_a/{name}\", \"type\": \"text/plain; charset=utf-8\", \"size\": 1 }},\n    {{ \"file\": \"b.af1349b9.png\", \"url\": \"https://c.example/_a/b.af1349b9.png\", \"type\": \"image/png\", \"size\": 0 }}\n  ]\n}}\n"
    );
    assert_eq!(manifest(&outputs, "https://c.example"), expected);
    assert_eq!(manifest(&[], "https://c.example"), "{\n  \"files\": []\n}\n");
    assert!(manifest(&outputs[..1], "https://c\"\\\n").contains("https://c\\\"\\\\\\u000a/_a/"));
}
