+++
severity = "error"
summary = "The registry did not sign a package."
help = "Do not use the version. Tell the registry, and accept a new key only when it announces one, with `rt update`."
+++

A registry signs the checksum of every version with a key that it publishes. `rt.lock` says which key signed each package.
The version has no signature, or it is of another key, or the registry says of it something that it did not sign.
