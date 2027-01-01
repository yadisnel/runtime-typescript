//! Style sheets: the tokens, the rules, the names of a module and the shortest text.

use rtc_assets::css::{
    Address, Kind, Used, addressed, class_names, critical, name_of, parse, print, printed, remote_imports, scoped,
    shown, tokens,
};

fn shortest(source: &str) -> String {
    print(&parse(source).expect("a right sheet"))
}

/// The problems of a sheet, each with the text where it is.
fn problems(source: &str) -> Vec<(String, &str)> {
    let found = parse(source).expect_err("a wrong sheet");
    found.into_iter().map(|p| (p.message, &source[p.start..p.end])).collect()
}

fn kinds(source: &str) -> Vec<Kind> {
    tokens(source).iter().map(|token| token.kind).collect()
}

#[test]
fn the_tokens_keep_the_whole_text() {
    let source = "<!-- a{b:url( x.png )} --> @media #x \u{f1}\\\u{f1}\\41 b 'it\\'s' \"a\\\r\nb\" /* c */ 1.5e-3px -.5% +3 e(1) \\";
    let whole: String = tokens(source).iter().map(|token| token.text.to_string()).collect();
    assert_eq!(whole, source);
    assert!(tokens(source).iter().all(|token| source[token.start..].starts_with(&*token.text)));
}

#[test]
fn each_token_has_its_kind() {
    let cases = [
        ("a", Kind::Ident),
        ("--x", Kind::Ident),
        ("-a", Kind::Ident),
        ("-\\41", Kind::Ident),
        ("\\{", Kind::Ident),
        ("\\\u{20ac}a", Kind::Ident),
        ("a(", Kind::Function),
        ("url('", Kind::Function),
        ("url(a.png)", Kind::Url),
        ("URL( a.png )", Kind::Url),
        ("url(a\\ b)", Kind::Url),
        ("url(a b)", Kind::Broken),
        ("url(a\"b)", Kind::Broken),
        ("url(a", Kind::Broken),
        ("@media", Kind::At),
        ("@", Kind::Delim(b'@')),
        ("#fff", Kind::Hash),
        ("#", Kind::Delim(b'#')),
        ("'a'", Kind::Text),
        ("'a", Kind::Broken),
        ("'a\\", Kind::Broken),
        ("1", Kind::Number),
        ("+1.5E+3", Kind::Number),
        ("1%", Kind::Percentage),
        ("1e", Kind::Dimension),
        ("1e-x", Kind::Dimension),
        (".5rem", Kind::Dimension),
        (".", Kind::Delim(b'.')),
        ("-", Kind::Delim(b'-')),
        ("+", Kind::Delim(b'+')),
        ("\\", Kind::Broken),
        ("<", Kind::Delim(b'<')),
        ("<!--", Kind::Html),
        ("-->", Kind::Html),
        ("/* a */", Kind::Comment),
        ("/* a", Kind::Broken),
        (" \t\r\n\u{c}", Kind::Space),
        ("[", Kind::OpenSquare),
        ("]", Kind::CloseSquare),
        (",", Kind::Comma),
    ];
    for (source, kind) in cases {
        assert_eq!(kinds(source).first(), Some(&kind), "{source}");
    }
    assert_eq!(kinds("'a\nb"), [Kind::Broken, Kind::Space, Kind::Ident]);
    assert_eq!(kinds("1.a"), [Kind::Number, Kind::Delim(b'.'), Kind::Ident]);
}

#[test]
fn a_name_is_read_without_its_escapes() {
    assert_eq!(name_of("a\\:b"), "a:b");
    assert_eq!(name_of("\\31 23"), "123");
    assert_eq!(name_of("\\0000412"), "A2");
    assert_eq!(name_of("\\0 a\\d800 "), "\u{fffd}a\u{fffd}");
    assert_eq!(name_of("a\\"), "a");
}

#[test]
fn a_sheet_is_written_without_what_says_nothing() {
    let source = "@charset \"utf-8\";\n/* a */\n.card , .card > a:hover {\n  COLOR : #FFCC00 ;\n  margin: 0.50em 1.0px 0.0px -0.5px;\n\
                  \n  background: url( a.png ) no-repeat , red !important;\n}\n.none { }\n@media screen and (min-width : 40.0em) { .none {} }\n\
                  @media (width >= 40em) { a { b : c } }\n";
    assert_eq!(
        shortest(source),
        ".card,.card>a:hover{color:#fc0;margin:.5em 1px 0px -.5px;background:url( a.png ) no-repeat,red!important}\
         @media (width>=40em){a{b:c}}"
    );
}

#[test]
fn the_spaces_that_mean_something_stay() {
    let same = [
        ".a .b{c:d}",
        ".a :hover{c:d}",
        ".a:not(.b .c){c:d}",
        ":nth-child(2n + 1){c:d}",
        "a{b:calc(1px + 2px)}",
        "a{b:calc(1px - (2px + 3px))}",
        "a{b:1px -2px}",
        "a{b:var(--x) c}",
        "@media screen and (min-width:1px){a{b:c}}",
        "@supports not (display:grid){a{b:c}}",
        "a [b=c]{d:e}",
        "@scope (.a :hover) to (.b :focus){c{d:e}}",
        "@supports selector(.a :hover){b{c:d}}",
        "@keyframes a{}",
        "a{--x:  1.0  }",
    ];
    for source in &same[..same.len() - 1] {
        assert_eq!(shortest(source), *source);
    }
    // The text of a custom property is what a program reads, without the spaces at its ends.
    assert_eq!(shortest(same[same.len() - 1]), "a{--x:1.0}");
    assert_eq!(shortest("a{--x:#FFCC00 , 0.5}"), "a{--x:#FFCC00 , 0.5}");
    assert_eq!(shortest("a{--x:;--y: {a:b}}"), "a{--x: ;--y:{a:b}}");
    // The space after the digits of an escape is part of it.
    assert_eq!(shortest(".\\61/**/ .b{c:d}"), ".\\61  .b{c:d}");
    assert_eq!(shortest(".\\\\61 .b{c:d}"), ".\\\\61 .b{c:d}");
    assert_eq!(shortest("a + b , a ~ b{c:1px / 2px}"), "a+b,a~b{c:1px/2px}");
}

#[test]
fn a_comment_that_kept_two_tokens_apart_goes_only_when_they_stay_two() {
    assert_eq!(shortest("a{b:c/**/d}"), "a{b:c/**/d}");
    assert_eq!(shortest("a{b:1/**/2 3/**/, 4}"), "a{b:1/**/2 3,4}");
    assert_eq!(shortest("a{b:1/**/% }"), "a{b:1/**/%}");
    assert_eq!(shortest("a{b:+/**/1 //**/* @/**/c #/**/d}"), "a{b:+/**/1//**/* @/**/c #/**/d}");
}

#[test]
fn colours_have_one_digit_for_two_equal_ones() {
    let cases = [("#AABBCC", "#abc"), ("#AABBCD", "#aabbcd"), ("#11223344", "#1234"), ("#FFF", "#fff"), ("#ab", "#ab")];
    for (from, to) in cases {
        assert_eq!(shortest(&format!("a{{b:{from}}}")), format!("a{{b:{to}}}"));
    }
    assert_eq!(shortest("#AABBCC{b:#Gab}"), "#AABBCC{b:#Gab}");
}

#[test]
fn rules_may_be_inside_others() {
    let source = ".a { b: c; &:hover { d: e } .f & { g: h } i:hover { j: k } @media print { l: m; } n: o }";
    assert_eq!(shortest(source), ".a{b:c;&:hover{d:e}.f &{g:h}i:hover{j:k}@media print{l:m}n:o}");
}

#[test]
fn a_rule_without_a_block_ends_with_a_semicolon() {
    let source =
        "@import \"a.css\" layer(b); @layer a , b; @layer c {} @font-face { src : url(\"x\") } @namespace x url(y);";
    assert_eq!(
        shortest(source),
        "@import \"a.css\" layer(b);@layer a,b;@layer c{}@font-face{src:url(\"x\")}@namespace x url(y)"
    );
}

#[test]
fn what_a_browser_would_drop_is_a_problem() {
    let cases = [
        ("a { b: c", "A block has no `}`", ""),
        ("a { b: c } }", "This `}` closes nothing", "}"),
        ("a { b: c /* d }", "This comment has no `*/`", "/* d }"),
        ("a { b: 'c }", "This text does not end in its line", "'c }"),
        ("a { b: url(c'd) }", "This URL needs quotes", "url(c'd)"),
        ("a\\\n{ b: c }", "This `\\` escapes nothing", "\\"),
        ("a { b: ; }", "This property has no value", "b"),
        ("a { b: !important }", "This property has no value", "b"),
        ("a { b c; }", "This is neither a declaration nor a rule", "b"),
        ("a", "This is neither a declaration nor a rule", "a"),
        ("a { composes: b }", "No browser reads `composes`: give the element both classes", "composes"),
        (":global .a { b: c }", "`:global` takes what it leaves as it is between brackets: `:global(.name)`", "global"),
        ("p :local(.a) { b: c }", "The classes of a module are its own without `:local`", "local("),
        ("a { b: (c; d: e }", "This bracket does not close the last open one", "}"),
    ];
    for (source, message, place) in cases {
        assert!(problems(source).contains(&(message.to_owned(), place)), "{source}: {:?}", problems(source));
    }
    assert!(problems("a[b").iter().any(|(message, _)| message == "A bracket is not closed"));
    let deep = "a{".repeat(80);
    assert_eq!(problems(&deep)[0].0, "There are too many blocks one inside another");
}

#[test]
fn no_text_stops_the_parser() {
    let parts = [
        "a",
        "{",
        "}",
        "(",
        ")",
        "[",
        "]",
        ":",
        ";",
        "@b",
        " ",
        "'",
        "!",
        "important",
        "/*",
        "*/",
        "url(",
        "\\",
        "--c",
        ",",
    ];
    // Every text of four parts.
    for number in 0..parts.len().pow(4) {
        let place = |power: u32| parts[number / parts.len().pow(power) % parts.len()];
        let source = [place(0), place(1), place(2), place(3)].concat();
        let Ok(sheet) = parse(&source) else { continue };
        let short = print(&sheet);
        let again = parse(&short).unwrap_or_else(|problems| panic!("{source:?} gives {short:?}: {problems:?}"));
        assert_eq!(print(&again), short, "{source:?}");
    }
}

#[test]
fn a_module_has_its_own_classes_and_animations() {
    let source = ".card, .card:not(.big) > .item\\:x .card { animation: 1s Spin, other 2s; animation-name: Spin; color: Spin }\
                  :global(.page:not(.x)) .card { a: b } @keyframes Spin { from { b: c } }\
                  @media print { .big { d: e; .inner & { f: g } } } @scope (.card) to (.end) { h { i: j } } @layer card.x;";
    let made = scoped(parse(source).expect("a right sheet"), "7f");
    assert_eq!(
        print(&made.sheet),
        ".card_7f,.card_7f:not(.big_7f)>.item\\:x_7f .card_7f{animation:1s Spin_7f,other 2s;animation-name:Spin_7f;color:Spin}\
         .page:not(.x) .card_7f{a:b}@keyframes Spin_7f{from{b:c}}\
         @media print{.big_7f{d:e;.inner_7f &{f:g}}}@scope (.card_7f) to (.end_7f){h{i:j}}@layer card.x"
    );
    let names: Vec<(&str, &str)> = made.classes.iter().map(|(name, own)| (name.as_str(), own.as_str())).collect();
    let expected =
        [("big", "big_7f"), ("card", "card_7f"), ("end", "end_7f"), ("inner", "inner_7f"), ("item:x", "item:x_7f")];
    assert_eq!(names, expected);
}

#[test]
fn the_old_property_and_a_name_between_quotes_follow_their_animation() {
    let source = ".a { animation: spin 1s; -webkit-animation-name: spin; animation-name: \"in out\", \"other\"; content: \"in out\" }\
                  @keyframes spin { from { b: c } } @keyframes \"in out\" { from { b: c } }";
    let made = scoped(parse(source).expect("a right sheet"), "7f");
    assert_eq!(
        print(&made.sheet),
        ".a_7f{animation:spin_7f 1s;-webkit-animation-name:spin_7f;animation-name:\"in out_7f\",\"other\";\
         content:\"in out\"}@keyframes spin_7f{from{b:c}}@keyframes \"in out_7f\"{from{b:c}}"
    );
}

#[test]
fn some_tokens_have_their_shortest_text_too() {
    assert_eq!(printed(&tokens("1px  solid #FF0000")), "1px solid #f00");
}

#[test]
fn the_addresses_of_files_become_the_served_ones() {
    let source = "@import 'b.css' layer(x); @import url(\"c.css\"); @import \"https://a.example/d.css\";\
                  a { b: url( img/a\\ b.png ), url('q\\\".png'), url(#c), url(data:image/png;base64,AA), url(//cdn.example/x);\
                  c: image-set(\"d.png\" 1x, url(e.png) 2x type(\"image/png\")); content: \"f.png\"; g: url() \"long\\\nname\" }";
    let mut seen = Vec::new();
    let sheet = addressed(parse(source).expect("a right sheet"), &mut |address: &Address| {
        assert!(source[address.start..address.end].len() >= address.path.len());
        seen.push(address.path.clone());
        (address.path != "e.png").then(|| format!("/_a/{}", address.path))
    });
    assert_eq!(seen, ["b.css", "c.css", "img/a b.png", "q\".png", "d.png", "e.png"]);
    assert_eq!(
        print(&sheet),
        "@import \"/_a/b.css\" layer(x);@import url(\"/_a/c.css\");@import \"https://a.example/d.css\";\
         a{b:url(\"/_a/img/a b.png\"),url(\"/_a/q\\\".png\"),url(#c),url(data:image/png;base64,AA),url(//cdn.example/x);\
         c:image-set(\"/_a/d.png\" 1x,url(e.png) 2x type(\"image/png\"));content:\"f.png\";g:url() \"long\\\nname\"}"
    );
    let plain = addressed(parse("a{b:url(c)}").expect("a right sheet"), &mut |_| Some("/_a/c.1".to_owned()));
    assert_eq!(print(&plain), "a{b:url(/_a/c.1)}");
    let odd = addressed(parse("a{b:url(c)}").expect("a right sheet"), &mut |_| Some("d\n\\".to_owned()));
    assert_eq!(print(&odd), "a{b:url(\"d\\a \\\\\")}");
}

#[test]
fn the_texts_of_a_sheet_are_what_its_pages_show() {
    let source = "a::before { content: \"→\" attr(b) '\\2713' } @media print { q { quotes: \"«\" \"»\" } } /* ☀ */ i { color: red }";
    assert_eq!(shown(&parse(source).expect("a right sheet")), "→✓«»");
}

#[test]
fn an_import_of_another_site_is_a_problem() {
    let source = "@import 'a.css'; @import url(//a.example/b.css); @import \"https://a.example/c.css\"; @import a; d { e: url(http://x) }";
    let found = remote_imports(&parse(source).expect("a right sheet"));
    let places: Vec<&str> = found.iter().map(|problem| &source[problem.start..problem.end]).collect();
    assert_eq!(places, ["url(//a.example/b.css)", "\"https://a.example/c.css\""]);
    assert_eq!(found[0].message, "`//a.example/b.css` is in another site; copy the sheet into the project");
}

/// The critical rules of `source` for a page with `classes` and `elements`.
fn needed(source: &str, classes: &[&str], elements: &[&str]) -> String {
    let all = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    let used = Used { classes: all(classes), elements: all(elements) };
    print(&critical(&parse(source).expect("a right sheet"), &used))
}

#[test]
fn a_route_needs_only_the_rules_that_it_can_match() {
    let source = ".a, .z { b: c } .z { b: c } .a > .z { b: c } P.a { b: c } h1 { b: c } body { b: c } * { b: c } :root { --x: 1 }\
                  #id { b: c } [data-x=y] { b: c } .a:not(.z) { b: c } :is(.z, h1) { b: c } svg|p { b: c } .a::before { b: c }";
    assert_eq!(
        needed(source, &["a"], &["p"]),
        ".a,.z{b:c}P.a{b:c}body{b:c}*{b:c}:root{--x:1}#id{b:c}[data-x=y]{b:c}.a:not(.z){b:c}:is(.z,h1){b:c}svg|p{b:c}\
         .a::before{b:c}"
    );
}

#[test]
fn the_rules_inside_others_are_looked_at_too() {
    let source = "@media (width > 1px) { .z { b: c } } @media print { .a { b: c } .z { b: c } } @layer base { .z { b: c } }\
                  @layer x, y; .a { b: c; .z & { d: e } &:hover { f: g } } .z { .a { b: c } } @property --x { syntax: \"*\" }";
    assert_eq!(
        needed(source, &["a"], &[]),
        "@media print{.a{b:c}}@layer base{}@layer x,y;.a{b:c;&:hover{f:g}}@property --x{syntax:\"*\"}"
    );
}

#[test]
fn only_the_animations_and_fonts_that_are_named_go() {
    let source = "@keyframes spin { from { a: b } } @keyframes gone { from { a: b } } .a { animation: 1s spin; --f: 'Open Sans', x }\
                  .z { animation: gone; font-family: Other } @font-face { font-family: \"open sans\"; src: url(a) }\
                  @font-face { font-family: Other; src: url(b) } @font-face { src: url(c) }";
    assert_eq!(
        needed(source, &["a"], &[]),
        "@keyframes spin{from{a:b}}.a{animation:1s spin;--f:'Open Sans', x}@font-face{font-family:\"open sans\";src:url(a)}"
    );
}

#[test]
fn the_classes_of_a_sheet_are_those_of_its_selectors() {
    let source = ".a:not(.b) { b: c.d } @media (width > 1px) { h1.\\31 0 { .e & { b: c } } } @import url(x.y);";
    let names = class_names(&parse(source).expect("a right sheet"));
    assert_eq!(names.iter().map(String::as_str).collect::<Vec<_>>(), ["10", "a", "b", "e"]);
}
