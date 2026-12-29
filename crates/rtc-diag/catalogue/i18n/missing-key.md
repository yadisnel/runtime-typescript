+++
severity = "warning"
summary = "A translation does not have a message of the base locale."
help = "Write the message in that locale. Until then its place is taken by the one of the base locale."
+++

The first argument of `defineMessages` has the messages of the base locale. The program shows them in place of those that a translation lacks, so a person may see two languages in one page.

```ts wrong
import { defineMessages } from "rt:i18n";

export const texts = defineMessages(
  { title: "Your cart", empty: "Nothing yet" },
  { es: { title: "Tu cesta" } },
);
```

```ts right
import { defineMessages } from "rt:i18n";

export const texts = defineMessages(
  { title: "Your cart", empty: "Nothing yet" },
  { es: { title: "Tu cesta", empty: "Aún no hay nada" } },
);
```
