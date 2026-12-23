//! The placeholders of the templates of `format`.

use rt_std_text::format::{Argument, Invalid, Part, Placeholder, Spec, parts};

fn placeholders(template: &str) -> Result<Vec<Placeholder>, Invalid> {
    let value = |part| if let Part::Value(placeholder) = part { Some(placeholder) } else { None };
    Ok(parts(template)?.into_iter().filter_map(value).collect())
}

fn arguments(template: &str) -> Vec<Argument> {
    placeholders(template).expect("a template").into_iter().map(|one| one.argument).collect()
}

/// The kind of the specifiers `spec`.
fn kind(spec: &str) -> Result<Option<char>, Invalid> {
    let found = placeholders(&format!("{{:{spec}}}"))?;
    let [Placeholder { argument: Argument::At(0), spec }] = found.as_slice() else { panic!("{found:?}") };
    Ok(spec.kind)
}

#[test]
fn a_placeholder_names_its_argument() {
    assert!(arguments("").is_empty());
    assert!(arguments("{{}} año {{").is_empty());
    let field = Argument::Field("name".to_owned());
    assert_eq!(arguments("{} {1} {{{}}} {name:>4}"), [Argument::At(0), Argument::At(1), Argument::At(1), field]);
    assert_eq!(arguments("{99999999999999999999999}"), [Argument::At(usize::MAX)]);
}

#[test]
fn the_specifiers_have_an_order() {
    for plain in ["", "5", "<5", "*^6", "😀>4", "<<", "+", "#", "05", "+#010", ".2", "+08.3"] {
        assert_eq!(kind(plain), Ok(None), "{plain}");
    }
    for (spec, expected) in [("x", 'x'), ("#06X", 'X'), ("o", 'o'), ("b", 'b'), (".1e", 'e'), ("?", '?'), ("*<9?", '?')]
    {
        assert_eq!(kind(spec), Ok(Some(expected)), "{spec}");
    }
    for wrong in ["q", ".", ".x", "5+", "#+", "xx", "**<5", "x5", "é"] {
        assert_eq!(kind(wrong), Err(Invalid::Spec(2..2 + wrong.len())), "{wrong}");
    }
}

#[test]
fn the_specifiers_say_how_a_value_is_written() {
    let found = placeholders("{:}{:*^+#012.3x}{:.0}").unwrap();
    let specs: Vec<Spec> = found.into_iter().map(|one| one.spec).collect();
    let all = Spec {
        fill: '*',
        align: Some('^'),
        plus: true,
        prefix: true,
        zeros: true,
        width: 12.0,
        precision: Some(3.0),
        kind: Some('x'),
    };
    assert_eq!(specs, [Spec::default(), all, Spec { precision: Some(0.0), ..Spec::default() }]);
}

#[test]
fn the_texts_go_between_the_placeholders() {
    let text = |text: &str| Part::Text(text.to_owned());
    let value = |place| Part::Value(Placeholder { argument: Argument::At(place), spec: Spec::default() });
    assert_eq!(parts("a{{{}}}{}b{0}"), Ok(vec![text("a{"), value(0), text("}"), value(1), text("b"), value(0)]));
    assert_eq!(parts("{{}}"), Ok(vec![text("{}")]));
    assert_eq!(parts(""), Ok(Vec::new()));
}

#[test]
fn what_is_wrong_has_its_place() {
    assert_eq!(placeholders("a {"), Err(Invalid::Brace(2)));
    assert_eq!(placeholders("a } b"), Err(Invalid::Brace(2)));
    assert_eq!(placeholders("ñ {0:qq}"), Err(Invalid::Spec(6..8)));
}
