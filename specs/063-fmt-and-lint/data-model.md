# Data model: 063 `rt fmt` and `rt lint`

Lint finding: rule, severity, span, message, fix. It is a diagnostic of 016 whose code is the rule.

`rt-lint` reads each module once into two tables, which its rules share:

- `Names`: the names of values and types that the module declares, each with its scope, its reads and its writes. The
  typed IR has no references in types nor in code that never runs, so the rules resolve names by themselves.
- `Nodes`: the expressions, statement lists, loops, `catch` clauses, typed places and types of the module.
