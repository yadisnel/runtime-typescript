+++
severity = "error"
summary = "The packages of a workspace import each other."
help = "Move what both need to a package of its own, or set `allow_cycles = true` in `[workspace]`."
+++

Nobody can use one of the packages of a cycle without the others. The notes have one import for each step of the cycle.
The modules inside a package may still import each other.
