# Data model: 015 Compile-time evaluation

Cache entry: key (BLAKE3 of the closure's IR, the toolchain version and the read files' hashes), value (serialized
result bytes and the list of files read with their hashes).
