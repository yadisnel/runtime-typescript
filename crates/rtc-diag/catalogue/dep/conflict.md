+++
severity = "error"
summary = "Two packages need versions of a third one that do not go together."
help = "Change one of the requirements of the message, or update the package that has the older one."
+++

Each package is once in a program, so one version has to fit everybody who needs it. The message has each requirement
with the packages that lead to it from your project:

```text
error[dep::conflict]: no version of `x` fits every requirement
  = note: a → x ^1
  = note: b → x ^2
```

Look for a version of `a` that takes `x` 2, or of `b` that takes `x` 1.
