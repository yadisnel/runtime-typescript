# CLAUDE.md — registry/

The root `CLAUDE.md` applies here in full. This folder is the rt package registry (061, D-014): an rt application
written in rt itself, with its API, its web pages and its build workers.

- It is built and tested with the `rt` of this repository (`rt build`, `rt test`), never with another runtime.
- The web pages follow the "Interface" rules of the common block and are rendered with `rt:ui`.
- It accepts only packages that pass `rt check`; it builds each version on `linux-x64` and `linux-arm64`, runs its tests
  and generates its documentation with `rt doc`.
- Every deployment of the registry is an infrastructure action and needs the owner's yes for that deployment.
