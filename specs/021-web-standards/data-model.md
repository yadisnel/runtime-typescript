# Data model: 021 Web standards

A server `Request` holds the engine request (method, target, header slices into the read buffer) and a body source; a
`Response` holds status, a `Headers` list and a body (bytes, string, stream or file range for `sendfile`). `Headers` is
an ordered list of (lower-case name, value) pairs with a small index.
