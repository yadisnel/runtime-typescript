+++
severity = "error"
summary = "The registry does not have that package, or no version of it fits."
help = "Write a name and a version that the registry has."
+++

A registry answered that it has no package with that name, or none of its versions meets the requirement. A version that
its author withdrew counts only for the projects that have it in `rt.lock`. A package that asks for a later version of rt
does not count either.
