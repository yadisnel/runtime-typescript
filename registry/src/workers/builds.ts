// The reference builds: each version is built on each architecture, with its IR, its tests and its
// documentation. The queue is the table `builds`, so any replica takes the next one.
import { Bytes } from "rt:bytes";
import { sql, type Transaction, transaction } from "rt:sql";
import { Duration, Timestamp } from "rt:time";

import { settings } from "../config.ts";
import { fullName } from "../lib/names.ts";
import { compiledSeal, instant } from "../lib/seal.ts";
import type { Files } from "../lib/tar.ts";
import "../server/database.ts";
import { currentSigner, maySign } from "../server/keys.ts";
import { keep, keyOf, read, type Stored } from "../server/objects.ts";
import { run, type Target } from "../server/sandbox.ts";

interface BuildRow {
  id: i64;
  version_id: i64;
  scope: string;
  name: string;
  version: string;
  checksum: string;
  target: Target;
  toolchain: string;
  attempts: i32;
}

type Tests = "passed" | "failed" | "none";

/** What the containers did with a version. */
interface Built {
  readonly state: "passed" | "failed";
  readonly tests: Tests | null;
  readonly log: string;
  readonly ir: Stored | null;
  readonly documents: Documents | null;
}

interface Documents {
  readonly json: Stored;
  readonly index: Stored;
  readonly full: Stored;
}

const BUILD_TIME = Duration.minutes(5);
const TEST_TIME = Duration.minutes(4);
const ARCHIVE = "package.tar.zst";
const IR = "ir.tar.zst";
const DOC_JSON = "doc.json";
const DOC_INDEX = "llms.txt";
const DOC_FULL = "llms-full.txt";
const ZSTD = "application/zstd";
const JSON_TYPE = "application/json";
const TEXT = "text/plain; charset=utf-8";
/** What `test.sh` ends with for a package without tests. */
const NO_TESTS = 66;

/** What `build.sh` ends with when the image has another `rt` than the one of the settings. */
const OTHER_TOOLCHAIN = 78;

/**
 * Takes the oldest build that waits, for the `rt` that the image has now. One whose worker has said nothing for ten
 * minutes waits again, three times.
 */
async function claimed(targets: readonly Target[]): Promise<BuildRow | null> {
  await sql`
    update builds set state = 'failed', finished_at = now(),
      log = 'the build did not end in three attempts'
    where state = 'running' and attempts >= 3 and claimed_at < now() - interval '10 minutes'
  `.exec();
  const row = await sql<BuildRow>`
    update builds b set state = 'running', attempts = attempts + 1, claimed_at = now(),
      toolchain = ${settings().builder.toolchain}
    from versions v join packages p on p.id = v.package
    where v.id = b.version and b.id = (
      select id from builds
      where target = any(${[...targets]}) and (state = 'queued'
        or (state = 'running' and claimed_at < now() - interval '10 minutes'))
      order by id limit 1 for update skip locked
    )
    returning b.id, v.id as version_id, p.scope, p.name, v.version, v.checksum, b.target, b.toolchain,
      b.attempts
  `.maybeOne();
  return row ?? null;
}

async function archiveOf(checksum: string): Promise<Bytes> {
  const { body } = await read(keyOf("archives", checksum));
  return Bytes.from(await new Response(body).bytes());
}

async function documentsOf(files: Files): Promise<Documents | null> {
  const [json, index, full] = [DOC_JSON, DOC_INDEX, DOC_FULL].map((name) => files.get(name));
  if (json === undefined || index === undefined || full === undefined) {
    return null;
  }
  return {
    json: await keep("documents", json, JSON_TYPE),
    index: await keep("documents", index, TEXT),
    full: await keep("documents", full, TEXT),
  };
}

function testsOf(code: number | null): Tests {
  if (code === NO_TESTS) {
    return "none";
  }
  return code === 0 ? "passed" : "failed";
}

/** Builds a version. The tests, which are code of the package, go in another container after everything else. */
async function built(row: BuildRow): Promise<Built> {
  const { scope, name, version, checksum, target, toolchain } = row;
  const files = new Map([[ARCHIVE, await archiveOf(checksum)]]);
  const environment: [string, string][] = [
    ["REGISTRY", settings().builder.registry],
    ["PACKAGE", fullName(scope, name)],
    ["VERSION", version],
    ["TOOLCHAIN", toolchain],
  ];
  const build = await run(target, { script: "build", files, environment, time: BUILD_TIME });
  if (build.code === OTHER_TOOLCHAIN) {
    // It is no fault of the package: the build goes back to the queue until the settings are right.
    await sql`
      update builds set state = 'queued', attempts = attempts - 1, claimed_at = null
      where id = ${row.id} and state = 'running' and attempts = ${row.attempts}
    `.exec();
    throw new Error(build.log.trim());
  }
  const ir = build.files.get(IR);
  if (build.code !== 0 || ir === undefined) {
    const why = build.code === null ? "\nthe build did not end in time" : "";
    return { state: "failed", tests: null, log: build.log + why, ir: null, documents: null };
  }
  // The tests have their own ten minutes.
  await sql`update builds set claimed_at = now() where id = ${row.id}`.exec();
  const tested = await run(target, { script: "test", files, environment, time: TEST_TIME });
  const tests = testsOf(tested.code);
  return {
    state: tests === "failed" ? "failed" : "passed",
    tests,
    log: `${build.log}\n${tested.log}`,
    ir: tests === "failed" ? null : await keep("ir", ir, ZSTD),
    documents: await documentsOf(build.files),
  };
}

/** The signature of an IR; null for a build without one. */
async function sealed(tx: Transaction, row: BuildRow, ir: Stored | null): Promise<string | null> {
  if (ir === null) {
    return null;
  }
  const now = Timestamp.fromEpochSeconds(Timestamp.now().epochSeconds);
  if (!await maySign(tx, now)) {
    // The build waits for a replica that has the new key.
    throw new Error("this replica has a key that signs no more");
  }
  const { scope, name, version, checksum: source, target, toolchain } = row;
  return compiledSeal(currentSigner(), {
    name: fullName(scope, name),
    version,
    source,
    target,
    toolchain,
    checksum: ir.checksum,
    built: instant(now),
  });
}

/** Writes what a build did, unless another worker has taken it since. */
async function finish(tx: Transaction, row: BuildRow, done: Built): Promise<void> {
  const { state, tests, log, ir, documents } = done;
  const seal = await sealed(tx, row, ir);
  const { rowsAffected } = await tx.sql`
    update builds set state = ${state}, finished_at = now(), tests = ${tests}, log = ${log},
      ir_key = ${ir?.key}, ir_checksum = ${ir?.checksum}, ir_size = ${ir?.size},
      ir_seal = ${seal}
    where id = ${row.id} and state = 'running' and attempts = ${row.attempts}
  `.exec();
  if (rowsAffected > 0 && documents !== null) {
    // Both architectures give the same documentation, and the first one stays.
    await tx.sql`
      insert into documents (version, json_key, index_key, full_key)
      values (${row.version_id}, ${documents.json.key}, ${documents.index.key}, ${documents.full.key})
      on conflict (version) do nothing
    `.exec();
  }
}

/** Does the next build. False when there is none. */
export async function next(targets: readonly Target[]): Promise<boolean> {
  const row = await claimed(targets);
  if (row === null) {
    return false;
  }
  const done = await built(row);
  await transaction((tx) => finish(tx, row, done));
  return true;
}
