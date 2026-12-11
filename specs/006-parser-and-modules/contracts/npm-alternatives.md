# Contract: npm alternatives in diagnostics

`crates/rtc-resolve/data/npm-alternatives.toml` maps package names to the rt modules that cover them. A test checks
that every `rt:` module named has a contract in the specifications (`# Contract: \`rt:<m>\``), and that the file and
this table agree.

| npm package | Suggested rt module |
| --- | --- |
| `express`, `fastify`, `koa`, `hono` | `rt:http` |
| `axios`, `node-fetch`, `got`, `undici` | `fetch`, `rt:http` client |
| `pg`, `mysql2`, `better-sqlite3`, `knex`, `prisma`, `drizzle-orm` | `rt:sql`, `rt:postgres`, `rt:mysql`, `rt:sqlite` |
| `ioredis`, `redis` | `rt:redis` |
| `lodash`, `underscore`, `ramda` | `rt:collections`, the language core |
| `date-fns`, `dayjs`, `moment`, `luxon` | `rt:time` |
| `zod`, `yup`, `joi`, `ajv` | `rt:validate` |
| `jsonwebtoken`, `jose`, `bcrypt`, `argon2`, `passport` | `rt:auth`, `rt:crypto` |
| `winston`, `pino` | `rt:log` |
| `react`, `preact`, `solid-js`, `vue` | `rt:ui` |
| `nodemailer` | `rt:mail` |
| `aws-sdk`, `@aws-sdk/client-s3` | `rt:storage` |
| `ws`, `socket.io` | `rt:ws`, `rt:sse` |
| `jest`, `vitest`, `mocha` | `rt:test` |
| `commander`, `yargs` | `rt:cli` |
| `dotenv`, `convict` | `rt:config` |
| `uuid`, `nanoid` | `crypto.randomUUID`, `rt:crypto` |
| `i18next` | `rt:i18n` |
| `prom-client`, `@opentelemetry/api` | `rt:metrics`, `rt:trace` |
