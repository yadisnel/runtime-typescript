+++
severity = "error"
summary = "A template of `Template.compile` is wrong, or names a variable that its type does not have."
help = "Name a field of the type argument of `Template.compile`, or add the field to that type."
+++

The compiler reads the template of `Template.compile` when it is a literal or a constant. `{{ name }}` is a field of the variables, or of the element of the `{{#each items}}` block around it. A variable that does not exist would leave its place empty each time the template is rendered. The variable of `{{#each items}}` has to be an array. A tag that does not exist, or a block without its end, gives this error too.

```ts wrong
import { Template } from "rt:text";

const greeting = Template.compile<{ name: string }>("Hello {{ user }}");

export function greet(name: string): string {
  return greeting.render({ name });
}
```

```ts right
import { Template } from "rt:text";

const greeting = Template.compile<{ name: string }>("Hello {{ name }}");

export function greet(name: string): string {
  return greeting.render({ name });
}
```
