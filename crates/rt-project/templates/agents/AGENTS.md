<!-- rt:agents:start -->
## Working on this rt project

rt compiles a strict subset of TypeScript to one native executable. There is no JavaScript engine, so what cannot be
compiled is an error of `rt check`. `rt agents update` rewrites the text between the two marks of this file. Write the
rules of your project outside them.

### Commands

- `rt check` finds the errors without building. Run it after every edit; `rt check --format json` prints them one per
  line.
- `rt explain <code>` explains an error, with a program that has it and one that does not.
- `rt test` runs the files `*.test.ts`.
- `rt fmt` and `rt lint` format the code and look for mistakes.
- `rt dev` runs the server and builds it again when a file changes.
- `rt build --release` makes the executable.

### Files

- `rt.toml` is the manifest. It has the name of the project, its dependencies and the settings of the server, and an
  unknown key is an error.
- `src/main.ts` exports the server. `src/routes/` has one file per route when the project uses routes.
- `tests/` has the tests, which import from `rt:test`.
- `rt-env.d.ts` and `.rt/` are written by rt. Do not edit them.

### Rules of the language

- There is no `any`. Take `unknown` and narrow it with a guard.
- An object has the fields of its type. `delete`, index signatures and dynamic keys are errors; use `HashMap` of
  `rt:collections`.
- Declare with `let` and `const`, never with `var`, and loop with `for…of`, never with `for…in`.
- `==` compares only against `null` or `undefined`.
- `eval`, `Proxy`, `Reflect`, `with`, `require` and changes to a prototype are errors.
- `this` is only for the inside of a class.
- `throw` takes an `Error`.
- The element at an index of an array may be `undefined`. Check it before you use it.
- `number` is a 64-bit float. The types `i32`, `i64`, `u8`, `u32`, `u64`, `f32` and `f64` need no import.

### What does not exist, and what to use

- Instead of npm packages and `node_modules`, import the modules `rt:*` of the toolchain, or run `rt add @scope/name`
  for a package of the registry of rt.
- Instead of `process.env` and `dotenv`, use `rt:config`.
- Instead of the `fs` of Node, use `rt:fs`.
- Instead of `http.createServer`, Express or Fastify, export the handler from `src/main.ts`, or write files in
  `src/routes/`.
- Instead of `pg`, Prisma or Drizzle, use `rt:sql`.
- Instead of the `crypto` of Node, use `rt:crypto`.
- Instead of `node-cron`, call `schedule` of `rt:http`.
- Instead of React and its hooks, write components and signals with `rt:ui`.
- Instead of Jest or Vitest, use `rt:test`.

### Tools for agents

`.mcp.json` registers `rt mcp`, a server of the Model Context Protocol. Its tools check the project, explain errors and
search the documentation of the installed version. Prefer them to reading the output of the commands.
<!-- rt:agents:end -->
