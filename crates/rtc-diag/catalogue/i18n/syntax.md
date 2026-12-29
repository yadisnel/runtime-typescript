+++
severity = "error"
summary = "A message is not of the syntax of ICU MessageFormat."
help = "Close every brace, give an `other` case to each `plural` and `select`, and write a brace of the text between apostrophes, as in `'{'`."
+++

The compiler reads the messages that it knows, so a wrong one is an error before the program runs. One that comes from outside throws `SyntaxError` with code `ERR_I18N_SYNTAX`.

```ts wrong
import { defineMessages } from "rt:i18n";

export const texts = defineMessages({ items: "{count, plural, one {# item}}" }, {});
```

```ts right
import { defineMessages } from "rt:i18n";

export const texts = defineMessages({ items: "{count, plural, one {# item} other {# items}}" }, {});
```
