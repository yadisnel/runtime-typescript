# Data model: 014 Prototype, the fetch handler

No persistent data. A request in M0: method, target, headers (engine representation, viewed by `Headers` without
copying), body bytes up to the limit. A response: status, headers, body string or JSON bytes.
