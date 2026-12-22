# Data model: 032 `rt:net`

Resolver cache entry: name, type, records (none when the name has none), expiry. A core keeps 4,096. When there is no room
for one more, those that have ended go first, and then the half that ends soonest.

## Automatic HTTPS

Certificate record: domains, issuer, not before, not after, key (sealed), chain, OCSP response.
