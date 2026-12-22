# {{name}}

A server written in TypeScript and compiled by rt to one executable. `src/main.ts` answers the
requests and `tests/main.test.ts` checks its answers.

```sh
rt check   # find the errors without building
rt dev     # run the server and build it again when a file changes
rt test    # run the tests
rt build   # make the executable
```
