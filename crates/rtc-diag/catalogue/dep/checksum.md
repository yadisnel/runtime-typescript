+++
severity = "error"
summary = "The content of a package is not the one in `rt.lock`."
help = "Find out who changed the package before you accept its new content with `rt update`."
+++

A version never changes once it is published. The build stops when the registry or your `vendor/` folder gives a content
whose checksum is not the one that `rt.lock` has.
