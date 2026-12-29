+++
severity = "error"
summary = "npm has that package, and rt does not use npm packages."
help = "Use the module or the package that the message names."
+++

An rt program is compiled from strict TypeScript. A package of npm has JavaScript, which rt does not compile. Look for
what you need in the `rt:*` modules first and then in the registry of rt.
