# Contract: rewrites a machine applies

`rt check` shows these rewrites under the diagnostic, and `rt fix` makes them. A diagnostic outside the conditions of
its row has only its help.

| Code | Rewrite | Conditions |
| --- | --- | --- |
| `strict::annex-b` | `trimLeft` becomes `trimStart`, `trimRight` becomes `trimEnd`, and `toGMTString` becomes `toUTCString` | The member is one of the three |
| `strict::any` | `any` becomes `unknown` | None |
| `strict::for-in` | `for (const k in value)` becomes `for (const k of Object.keys(value))` | The value is one expression, with no comma operator |
| `strict::loose-equality` | `==` becomes `===`, and `!=` becomes `!==` | None |
| `strict::require` | `export = value` becomes `export default value`, and `import a = require("b")` becomes `import a from "b"` | The import is neither exported nor `import type` |
| `strict::throw-non-error` | `throw "text"` becomes `throw new Error("text")` | The value is a string literal or a template |
| `strict::var` | `var` becomes `let` | The meaning stays, as below |

`var` becomes `let` when all of this is true:

- The declaration is directly in a block, in the body of a function or in the module, or is the head of a loop.
- The names it declares appear in the function only after the declaration and inside its block. A name in a comment or
  after a dot does not count. The names may also appear in the block of another declaration of them, when the two blocks
  do not meet and both declarations give a first value.
- Inside a loop, every name has a first value and no function inside the block uses it: with `var` there is one
  variable for all the turns, and with `let` one for each.

## `rt fix`

```text
rt fix [paths…]
```

- It checks the project as `rt lint` does (063), makes the rewrites of its files in memory, and checks the result. A rewrite
  that gives an error the program did not have is not made. One that takes an error away may give a warning: without its
  last import, an export is unused. It goes on until no rewrite is left to make, and only then writes the files.
- With paths, the rewrites are those of the files they name, and the rest of the project is checked with them.
- Files of the standard library and of the dependencies are not changed. The byte order mark of a file stays.
- It prints the diagnostics that are left as `rt check` does, without the findings of the `lint::` rules, and then `made 3 rewrites in 2 files`, or
  `there is nothing to rewrite`. It ends in failure when an error is left.
