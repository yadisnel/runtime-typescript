+++
severity = "warning"
summary = "`tsconfig.json` changes an option that rt needs."
help = "Give the option the value of the message, or copy the `tsconfig.json` that `rt new` writes."
+++

rt compiles every project with the same options, whatever `tsconfig.json` says. Your editor and the official compiler
do read the file. With another value they accept code that rt refuses, or refuse code that rt compiles. Options that
are not in the file of `rt new` are yours to choose.

```json
{
  "compilerOptions": {
    "strict": true
  }
}
```
