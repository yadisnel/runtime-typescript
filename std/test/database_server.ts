// The database of a container of `testServer` (055 FR-005): an empty one in the server that `rt test` starts. `rt test`
// adds this module to the program when a test names it.
// @internal

import { mysql } from "../mysql/mod.ts";
import { postgres } from "../postgres/mod.ts";
import type { Database } from "../sql/database.ts";
import { scriptIn } from "../sql/transaction.ts";
import { use } from "./database.ts";
import { serverError } from "./errors.ts";
import { textAt } from "./found.ts";
import { testTime, testWait } from "./native.ts";
import { hosted } from "./server.ts";
import { ask } from "./service.ts";

/** How long the server has to answer after its container starts, and between two questions, in milliseconds. */
const PATIENCE = 60_000;
const PAUSE = 200;
const NANOS_PER_MILLI = 1_000_000;

function connected(url: string): Database {
  // The server is in this machine, and its certificate is of nobody.
  return url.startsWith("mysql:")
    ? mysql.connect(url, { tls: false })
    : postgres.connect(url, { tls: false });
}

/** Waits until the server answers. The clock of a test may be stopped, and this one is another. */
async function ready(server: Database): Promise<void> {
  const start = testTime();
  let error = await failureOf(server);
  while (error !== undefined) {
    if (testTime() - start > PATIENCE * NANOS_PER_MILLI) {
      throw serverError(`the database of the container does not answer: ${error.message}`);
    }
    await testWait(PAUSE);
    error = await failureOf(server);
  }
}

async function failureOf(server: Database): Promise<Error | undefined> {
  try {
    await server.sql`select 1`.exec();
    return undefined;
  } catch (error) {
    return error instanceof Error ? error : new Error(String(error));
  }
}

async function openInContainer(): Promise<() => Promise<void>> {
  const [answer, asked] = await ask(
    (word) => JSON.stringify({ word, database: true }),
    serverError,
  );
  await asked.close();
  const address = textAt(answer, "/address");
  const server = connected(address);
  try {
    await ready(server);
    // The processes of the other files share the server.
    const name = `test_${crypto.randomUUID().replaceAll("-", "")}`;
    await scriptIn(server, `create database ${name}`);
    const close = await use(connected(address.replace(/[^/]*$/, name)));
    return async () => {
      try {
        await close();
        await scriptIn(server, `drop database ${name}`);
      } finally {
        await server.close();
      }
    };
  } catch (error) {
    await server.close();
    throw error;
  }
}

hosted.databases.set("docker", openInContainer);
