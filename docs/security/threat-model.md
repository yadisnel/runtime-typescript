# Threat model

Each section is one component of rt: what an attacker wants from it, where data that nobody has checked enters, and the
threats of each STRIDE class (spoofing, tampering, repudiation, information disclosure, denial of service, elevation of
privilege) with the requirement that answers each one. A requirement is written as `NNN FR-NNN`: its text is in the
specification `specs/NNN-…/spec.md`. A change of a requirement that moves a boundary changes this document in the same
commit (056 FR-007). A class without a row has no threat in that component.

The machine where a program runs, its kernel and whoever may write its `rt.toml` or its environment are trusted. So is
the code of the application, which this document defends from its inputs and not from its author.

## Compiler and `comptime`

The assets are the files and the credentials of the machine that builds and the executable that it makes. Unchecked data
enters through the source of a dependency, read by the compiler, and the closures of `comptime` that run on that
machine.

| Class | Threat | Requirement |
| --- | --- | --- |
| Spoofing | An import takes the name of a module of a package that does not export it | 059 FR-012 |
| Tampering | A result of the cache is used for other sources | 018 FR-002, 015 FR-009 |
| Tampering | Two builds of the same sources differ, so that nobody can check an executable | 013 FR-010 |
| Repudiation | Nobody knows which packages an executable has inside | 013 FR-011 |
| Information disclosure | A `comptime` closure of a dependency reads the keys of the person who builds | 015 FR-004, 015 FR-005 |
| Denial of service | A source with deep nesting ends the compiler, or a closure never returns | 001 FR-023, 015 FR-004 |
| Elevation of privilege | A dependency runs code when it is installed | 056 FR-006, 059 FR-005 |

## Runtime and collector

The asset is the memory of the process. It holds the data of all the requests. Unchecked data enters through the
calls from compiled code to the runtime and the crates and C libraries that a program links.

| Class | Threat | Requirement |
| --- | --- | --- |
| Tampering | An object of the heap keeps a pointer to a request that ended and so reads the memory of another | 011 FR-016 |
| Tampering | Two cores write one object at a time | 011 FR-001 |
| Repudiation | A process that ends by a violation of its memory leaves no trace | 002 FR-022 |
| Information disclosure | The bytes of a key stay in memory after its last use | 046 FR-003 |
| Denial of service | A request takes the memory of the machine | 011 FR-012, 002 FR-024 |
| Denial of service | One task keeps its core from the others | 002 FR-023 |
| Denial of service | A text makes a regular expression go back an exponential number of times | 056 FR-009 |
| Elevation of privilege | Native code with memory errors enters a program unseen | 056 FR-010 |

## HTTP stack

The assets are the sessions of the users, the answers of the application and its availability. Unchecked data enters
through the bytes of each connection, the headers that a proxy adds and the files that a user uploaded.

| Class | Threat | Requirement |
| --- | --- | --- |
| Spoofing | Another site sends a form in the name of a user | 044 FR-006 |
| Spoofing | A client writes `X-Forwarded-For` to pass for another address | 033 FR-001 |
| Tampering | A request with two lengths hides another one from the proxy in front | 056 FR-002 |
| Tampering | A value with a line break adds a header to an answer | 056 FR-002 |
| Tampering | A text of a user runs as a script in the page of another | 056 FR-003 |
| Repudiation | A request leaves no line in the log | 033 FR-010 |
| Information disclosure | A script reads the cookie of the session | 033 FR-010 |
| Information disclosure | A path with `..` gives a file outside the public folder | 056 FR-002 |
| Information disclosure | The message of an error inside the program reaches the client | 033 FR-011 |
| Denial of service | Large bodies, slow clients, or small bodies that grow when they are decoded | 056 FR-002, 033 FR-016 |
| Denial of service | Rapid Reset and floods of `CONTINUATION` frames in HTTP/2 | 033 FR-015 |
| Elevation of privilege | A file that a user uploaded runs as a page of the application | 056 FR-012 |

## TLS and cryptography

The private keys of the certificates, the key that seals them and the data of the connections depend on code that reads
messages of the other end before it is authenticated, its certificates and the answers of the certificate authority.

| Class | Threat | Requirement |
| --- | --- | --- |
| Spoofing | A server shows a certificate that was revoked | 032 FR-013 |
| Spoofing | A program goes to production without checking the certificates | 056 FR-005 |
| Tampering | A record that was changed is taken as good, or one key seals too many records | 032 FR-004, 032 FR-014 |
| Repudiation | A certificate expires and nobody was told | 032 FR-012 |
| Information disclosure | The time of a comparison tells how much of a secret was right | 046 FR-003 |
| Information disclosure | The keys of the certificates are read from the disk | 032 FR-010 |
| Information disclosure | A key can be guessed because its random values can | 046 FR-005 |
| Denial of service | Password hashes stop the core that serves the other requests | 046 FR-004 |
| Elevation of privilege | A damaged certificate or handshake writes outside its buffer | 001 FR-023, 056 FR-011 |

## Clients of the standard library

The assets are the databases and services that the application may reach with their credentials. Unchecked data enters
through the values of a request that end in a query, a URL, a path or a token. The answers of the services are not checked
either.

| Class | Threat | Requirement |
| --- | --- | --- |
| Spoofing | A token without a signature, or signed with another algorithm, is accepted | 047 FR-004 |
| Spoofing | A sign-in that somebody else began is finished by the user | 047 FR-005, 047 FR-009 |
| Tampering | A value of a request becomes part of the text of a SQL query | 036 FR-002 |
| Tampering | A value of another type goes through where the program expects its own | 048 FR-002 |
| Repudiation | Nobody can tell which query a request made | 036 FR-010 |
| Information disclosure | A URL of a user takes the server to a private address or to the metadata of its cloud | 034 FR-009 |
| Information disclosure | A redirect takes the credentials of a request to another site | 034 FR-005 |
| Information disclosure | Stolen password hashes are tried by the thousand | 047 FR-003 |
| Denial of service | A service that does not answer keeps the requests waiting | 034 FR-007, 036 FR-004 |
| Elevation of privilege | A signed-in user acts on what belongs to another | 047 FR-010 |

## Registry and packages

An attacker who gets into the registry reaches the machines of everybody who installs a package, besides the archives
and the accounts of the authors, and the ways in are each upload and each archive that a client takes from the network.

| Class | Threat | Requirement |
| --- | --- | --- |
| Spoofing | Somebody publishes with a stolen password or token | 061 FR-012 |
| Tampering | The registry, or somebody in between, serves another archive | 059 FR-004, 061 FR-011 |
| Tampering | A published version changes its contents | 061 FR-005 |
| Repudiation | Nobody knows from which sources a package was made | 061 FR-010 |
| Information disclosure | An archive takes files that its author did not want to publish | 061 FR-002 |
| Denial of service | The registry is down on the day of a release | 059 FR-009 |
| Denial of service | An upload that is too large, or a build that never ends, stops the registry | 061 FR-002, 061 FR-003 |
| Elevation of privilege | A package runs code in the registry when it is built | 061 FR-003 |
| Elevation of privilege | A version with a known vulnerability stays in use | 059 FR-008, 061 FR-006 |

## Distribution of the toolchain

The asset is the key that signs the releases. An attacker who has it, or who changes an archive on its way or the
workflow that builds it, runs their own code on every machine that installs or upgrades rt.

| Class | Threat | Requirement |
| --- | --- | --- |
| Spoofing | Somebody else serves an installer or an upgrade | 058 FR-004, 058 FR-007 |
| Tampering | An archive has something that its sources do not | 058 FR-003, 058 FR-009 |
| Tampering | An action of the workflow changes after it was reviewed | 001 FR-016 |
| Repudiation | A release goes out and nobody approved it | 058 FR-006 |
| Information disclosure | The key that signs is read from a disk or a log | 058 FR-005 |
| Denial of service | An upgrade that fails leaves the machine without rt | 058 FR-007 |
| Elevation of privilege | A dependency of the compiler brings code that nobody read | 001 FR-004, 001 FR-008 |

