+++
severity = "error"
summary = "The placeholders of a message do not fit its call or the message of the base locale."
help = "Give the call every placeholder of the message, and write the ones of the base locale in each translation."
+++

A translation can only have the placeholders of the message of the base locale, since the calls are written for that one. A call gives a value to each placeholder of the message in every locale, and a number to those of `number`, `plural` and `selectordinal`.

```ts wrong
import { defineMessages } from "rt:i18n";

const texts = defineMessages({ hello: "Hello, {name}!" }, { es: { hello: "¡Hola, {nombre}!" } });

export function hello(name: string): string {
  return texts.t("hello", { name });
}
```

```ts right
import { defineMessages } from "rt:i18n";

const texts = defineMessages({ hello: "Hello, {name}!" }, { es: { hello: "¡Hola, {name}!" } });

export function hello(name: string): string {
  return texts.t("hello", { name });
}
```
