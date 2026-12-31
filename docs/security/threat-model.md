# Threat model

Each section is one component of rt: what an attacker wants from it, where data that nobody has checked enters, and the
threats of each STRIDE class (spoofing, tampering, repudiation, information disclosure, denial of service, elevation of
privilege). A class without a row has no threat in that component.

The machine where a program runs, its kernel and whoever may write its `rt.toml` or its environment are trusted. So is
the code of the application, which this document defends from its inputs and not from its author.

## Compiler and `comptime`

The assets are the files and the credentials of the machine that builds and the executable that it makes. Unchecked data
enters through the source of a dependency, read by the compiler, and the closures of `comptime` that run on that
machine.

| Class | Threat |
| --- | --- |
| Spoofing | An import takes the name of a module of a package that does not export it |
| Tampering | A result of the cache is used for other sources |
| Tampering | Two builds of the same sources differ, so that nobody can check an executable |
| Repudiation | Nobody knows which packages an executable has inside |
| Information disclosure | A `comptime` closure of a dependency reads the keys of the person who builds |
| Denial of service | A source with deep nesting ends the compiler, or a closure never returns |
| Elevation of privilege | A dependency runs code when it is installed |

## Runtime and collector

The asset is the memory of the process. It holds the data of all the requests. Unchecked data enters through the
calls from compiled code to the runtime and the crates and C libraries that a program links.

| Class | Threat |
| --- | --- |
| Tampering | An object of the heap keeps a pointer to a request that ended and so reads the memory of another |
| Tampering | Two cores write one object at a time |
| Repudiation | A process that ends by a violation of its memory leaves no trace |
| Information disclosure | The bytes of a key stay in memory after its last use |
| Denial of service | A request takes the memory of the machine |
| Denial of service | One task keeps its core from the others |
| Denial of service | A text makes a regular expression go back an exponential number of times |
| Elevation of privilege | Native code with memory errors enters a program unseen |

## HTTP stack

The assets are the sessions of the users, the answers of the application and its availability. Unchecked data enters
through the bytes of each connection, the headers that a proxy adds and the files that a user uploaded.

| Class | Threat |
| --- | --- |
| Spoofing | Another site sends a form in the name of a user |
| Spoofing | A client writes `X-Forwarded-For` to pass for another address |
| Tampering | A request with two lengths hides another one from the proxy in front |
| Tampering | A value with a line break adds a header to an answer |
| Tampering | A text of a user runs as a script in the page of another |
| Repudiation | A request leaves no line in the log |
| Information disclosure | A script reads the cookie of the session |
| Information disclosure | A path with `..` gives a file outside the public folder |
| Information disclosure | The message of an error inside the program reaches the client |
| Denial of service | Large bodies, slow clients, or small bodies that grow when they are decoded |
| Denial of service | Rapid Reset and floods of `CONTINUATION` frames in HTTP/2 |
| Elevation of privilege | A file that a user uploaded runs as a page of the application |

## TLS and cryptography

The private keys of the certificates, the key that seals them and the data of the connections depend on code that reads
messages of the other end before it is authenticated, its certificates and the answers of the certificate authority.

| Class | Threat |
| --- | --- |
| Spoofing | A server shows a certificate that was revoked |
| Spoofing | A program goes to production without checking the certificates |
| Tampering | A record that was changed is taken as good, or one key seals too many records |
| Repudiation | A certificate expires and nobody was told |
| Information disclosure | The time of a comparison tells how much of a secret was right |
| Information disclosure | The keys of the certificates are read from the disk |
| Information disclosure | A key can be guessed because its random values can |
| Denial of service | Password hashes stop the core that serves the other requests |
| Elevation of privilege | A damaged certificate or handshake writes outside its buffer |

## Clients of the standard library

The assets are the databases and services that the application may reach with their credentials. Unchecked data enters
through the values of a request that end in a query, a URL, a path or a token. The answers of the services are not checked
either.

| Class | Threat |
| --- | --- |
| Spoofing | A token without a signature, or signed with another algorithm, is accepted |
| Spoofing | A sign-in that somebody else began is finished by the user |
| Spoofing | The answer of a passkey is sent again, or from another session |
| Spoofing | A request with another host makes the program take the passkeys of another site |
| Tampering | A value of a request becomes part of the text of a SQL query |
| Tampering | A value of another type goes through where the program expects its own |
| Repudiation | Nobody can tell which query a request made |
| Information disclosure | A URL of a user takes the server to a private address or to the metadata of its cloud |
| Information disclosure | A redirect takes the credentials of a request to another site |
| Information disclosure | Stolen password hashes are tried by the thousand |
| Denial of service | A service that does not answer keeps the requests waiting |
| Elevation of privilege | A signed-in user acts on what belongs to another |

## Registry and packages

An attacker who gets into the registry reaches the machines of everybody who installs a package, besides the archives
and the accounts of the authors, and the ways in are each upload and each archive that a client takes from the network.

| Class | Threat |
| --- | --- |
| Spoofing | Somebody publishes with a stolen password or token |
| Spoofing | Who takes a session adds a second factor of their own |
| Tampering | The registry, or somebody in between, serves another archive |
| Tampering | A published version changes its contents |
| Repudiation | Nobody knows from which sources a package was made |
| Information disclosure | An archive takes files that its author did not want to publish |
| Denial of service | The registry is down on the day of a release |
| Denial of service | An upload that is too large, or a build that never ends, stops the registry |
| Elevation of privilege | A package runs code in the registry when it is built |
| Elevation of privilege | A version with a known vulnerability stays in use |

## Distribution of the toolchain

The asset is the key that signs the releases. An attacker who has it, or who changes an archive on its way or the
workflow that builds it, runs their own code on every machine that installs or upgrades rt.

| Class | Threat |
| --- | --- |
| Spoofing | Somebody else serves an installer or an upgrade |
| Tampering | An archive has something that its sources do not |
| Tampering | An action of the workflow changes after it was reviewed |
| Repudiation | A release goes out and nobody approved it |
| Information disclosure | The key that signs is read from a disk or a log |
| Denial of service | An upgrade that fails leaves the machine without rt |
| Elevation of privilege | A dependency of the compiler brings code that nobody read |

