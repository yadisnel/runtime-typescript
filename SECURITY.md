# Security policy

## Report a vulnerability

Report it in private from the "Security" tab of [yadisnel/runtime-typescript](https://github.com/yadisnel/runtime-typescript/security)
with "Report a vulnerability". Do not open an issue: everybody can read it before there is a fix.

Say which version you use (`rt --version`), what an attacker can do and the smallest program or request that shows it.

You get an answer within 3 working days, and a fix or a way to avoid the problem within 90 days. The date on which the
problem is made public is agreed with you, and the advisory names you unless you prefer otherwise.

## Supported versions

There is no release yet. Until the first one, fixes are made only on the main branch. From then on, the last minor
version has them.

## Advisories

Each fixed vulnerability is published as a [GitHub security advisory](https://github.com/yadisnel/runtime-typescript/security/advisories)
and in the advisory feed of the registry, under the name `rt`. `rt audit` reads that feed: it tells you whether your version
of rt, or that of a package of your `rt.lock`, is affected.

## Audits

Nobody outside the project has audited rt, its TLS and its cryptography included. The project audits them itself before
the first release, with the public test vectors of each algorithm and with fuzzing. If your use needs an independent audit,
take this into account.

The [threat model](docs/security/threat-model.md) says what rt protects in each of its parts.
