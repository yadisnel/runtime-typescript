//! What `rt check` says of the messages of `rt:i18n` (049 FR-002).

#[path = "support/library.rs"]
mod library;

use library::checked;

const SOURCE: &str = r#"import { defineMessages } from "rt:i18n";
const en = {
  hello: "Hello, {name}!",
  cart: { title: "Cart", items: "{count, plural, one {#} other {#}}" },
};
const es = { hello: "¡Hola, {nombre}!", cart: { title: "Cesta" } } as const;
const texts = defineMessages(en, { es, fr: { cart: { title: "{", items: "{count}" } } });
class Other {
  t(key: string): string {
    return key;
  }
}
export function run(key: "hello", count: string): string[] {
  return [
    texts.t("hello"),
    texts.t("hello", { name: "Ann" }),
    texts.t("cart.items", { count }),
    texts.t("cart.items", { count: 1 }),
    texts.t(key, { name: "Ann" }),
    new Other().t("hello"),
  ];
}
"#;

const COMPONENT: &str = r#"import { defineMessages, useT } from "rt:i18n";
const texts = defineMessages({ hello: "Hello, {name}!" }, {});
export function Greeting(): string {
  const t = useT(texts);
  return t("hello", { name: "Ann" }) + t("hello") + useT(texts)("hello", { nam: "Ann" });
}
"#;

#[test]
fn the_calls_of_what_use_t_gives_are_checked() {
    let (codes, shown) = checked(&[("src/main.ts".to_owned(), COMPONENT.to_owned())]);
    assert_eq!(codes, ["i18n::placeholder", "i18n::placeholder"], "{shown}");
}

#[test]
fn a_message_that_does_not_fit_is_reported_where_it_is_written() {
    let (mut codes, shown) = checked(&[("src/main.ts".to_owned(), SOURCE.to_owned())]);
    codes.sort_unstable();
    // The call without variables lacks the placeholders of both locales.
    let expected = [
        "i18n::missing-key",
        "i18n::missing-key",
        "i18n::placeholder",
        "i18n::placeholder",
        "i18n::placeholder",
        "i18n::placeholder",
        "i18n::placeholder",
        "i18n::placeholder",
        "i18n::syntax",
    ];
    assert_eq!(codes, expected, "{shown}");
    let messages = [
        "the locale `es` has no message `cart.items`",
        "the locale `fr` has no message `hello`",
        "the message `hello` of the base locale has no placeholder `nombre`",
        "the message has the placeholder `name`, and the call does not give it",
        "the message has the placeholder `nombre`, and the call does not give it",
        "`count` is a number in the message, and here it is of type `string`",
        "the brace at 0 has no name after it",
    ];
    for message in messages {
        assert!(shown.contains(message), "no `{message}` in\n{shown}");
    }
}
