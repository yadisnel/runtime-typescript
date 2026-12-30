// Publishing a version (061 FR-002, FR-005, FR-010): it is checked, signed and written once, and nothing of it changes later.
import type { Bytes } from "rt:bytes";
import { sql, type Transaction, transaction } from "rt:sql";
import { Timestamp } from "rt:time";

import { settings } from "../config.ts";
import { fullName } from "../lib/names.ts";
import { localStatement, runOf, workflowStatement } from "../lib/provenance.ts";
import { checksumOf, envelopeOf, instant, type Provenance, sealOf } from "../lib/seal.ts";
import { highest, identityOf, parseVersion } from "../lib/versions.ts";
import { isTaken } from "./database.ts";
import { currentSigner, maySign } from "./keys.ts";
import { keep } from "./objects.ts";
import { busy, conflict, notFound, unprocessable } from "./problems.ts";
import { targets } from "./sandbox.ts";
import type { Caller } from "./tokens.ts";
import { type Unpacked, verified } from "./verify.ts";

/** The version that somebody publishes, as its path says it. */
export interface Place {
  readonly scope: string;
  readonly name: string;
  readonly version: string;
}

/** What the transaction writes. */
interface Upload {
  readonly place: Place;
  readonly identity: string;
  readonly manifest: Unpacked;
  readonly checksum: string;
  readonly size: i64;
  readonly caller: Caller;
}

const ARCHIVE_TYPE = "application/zstd";

function exists({ scope, name, version }: Place): Error {
  return conflict(`\`${fullName(scope, name)}\` ${version} exists, and a version does not change`);
}

/** The version without what follows `+`. */
function identityIn(place: Place): string {
  const version = parseVersion(place.version);
  if (version === null) {
    throw unprocessable(`\`${place.version}\` is not a version`);
  }
  return identityOf(version);
}

async function refuseKnown(place: Place, identity: string): Promise<void> {
  const known = await sql<{ id: i64 }>`
    select v.id from versions v join packages p on p.id = v.package
    where p.scope = ${place.scope} and p.name = ${place.name} and v.identity = ${identity}
  `.maybeOne();
  if (known !== undefined) {
    throw exists(place);
  }
}

/** Publishes an archive and gives its checksum. Who calls has checked that the caller may. */
export async function publish(place: Place, archive: Bytes, caller: Caller): Promise<string> {
  const identity = identityIn(place);
  // The container is slow, so what the table already says goes first.
  await refuseKnown(place, identity);
  const manifest = await verified(archive);
  if (manifest.name !== fullName(place.scope, place.name) || manifest.version !== place.version) {
    throw unprocessable(
      `the archive is of \`${manifest.name}\` ${manifest.version}, not of the version of its path`,
    );
  }
  // The object is there before a row names it. One that no row names does no harm.
  const { size } = await keep("archives", archive, ARCHIVE_TYPE);
  const upload = { place, identity, manifest, checksum: checksumOf(archive), size, caller };
  try {
    await transaction((tx) => write(tx, upload));
  } catch (error) {
    throw isTaken(error) ? exists(place) : error;
  }
  return upload.checksum;
}

async function write(tx: Transaction, upload: Upload): Promise<void> {
  const packageId = await packageOf(tx, upload);
  const published = Timestamp.fromEpochSeconds(Timestamp.now().epochSeconds);
  if (!await maySign(tx, published)) {
    throw busy("the registry is changing its key: try again");
  }
  const version = await writeVersion(tx, packageId, published, upload);
  await writeStatement(tx, version, published, upload);
  const { toolchain } = settings().builder;
  await tx.sql`
    insert into builds (version, target, toolchain)
    select ${version}, target, ${toolchain} from unnest(${targets()}::text[]) as target
  `.exec();
  if (upload.caller.kind === "person") {
    await trust(tx, packageId, upload.manifest, upload.caller.account);
  }
  await refresh(tx, packageId);
}

/** The row of the package, locked until the end so that its highest version is right. */
async function packageOf(tx: Transaction, { place, caller }: Upload): Promise<i64> {
  const { scope, name } = place;
  if (caller.kind === "person") {
    await tx.sql`
      insert into packages (scope, name) values (${scope}, ${name}) on conflict do nothing
    `.exec();
  }
  const found = await tx.sql<{ id: i64 }>`
    select id from packages where scope = ${scope} and name = ${name} for update
  `.maybeOne();
  if (found === undefined) {
    throw notFound(`\`${fullName(scope, name)}\``);
  }
  return found.id;
}

async function writeVersion(
  tx: Transaction,
  packageId: i64,
  published: Timestamp,
  { place, identity, manifest, checksum, size, caller }: Upload,
): Promise<i64> {
  const provenance: Provenance = caller.kind === "workflow" ? "verified" : "unverified";
  const { name, version, rt, description, license, repository, keywords, readme } = manifest;
  const sealed = { name, version, checksum, published: instant(published), provenance };
  const signature = sealOf(currentSigner(), sealed);
  const row = await tx.sql<{ id: i64 }>`
    insert into versions (package, version, identity, checksum, size, rt, dependencies, description,
      license, repository, keywords, readme, published_at, published_by, run, provenance, signer,
      signature)
    values (${packageId}, ${place.version}, ${identity}, ${checksum}, ${size}, ${rt},
      ${JSON.stringify(manifest.dependencies)}::text::jsonb, ${description}, ${license},
      ${repository}, ${keywords}, ${readme}, ${published},
      ${caller.kind === "person" ? caller.account : null}::text::uuid,
      ${caller.kind === "workflow" ? runOf(caller.identity) : null}, ${provenance},
      ${signature.key}, ${signature.value})
    returning id
  `.one();
  return row.id;
}

async function writeStatement(
  tx: Transaction,
  version: i64,
  published: Timestamp,
  { manifest, checksum, caller }: Upload,
): Promise<void> {
  const subject = { name: manifest.name, version: manifest.version, checksum };
  const statement = caller.kind === "workflow"
    ? workflowStatement(subject, caller.identity, instant(published))
    : localStatement(subject, instant(published));
  const envelope = JSON.stringify(envelopeOf(currentSigner(), statement));
  await tx.sql`
    insert into attestations (version, envelope) values (${version}, ${envelope})
  `.exec();
}

/** Notes the workflow that may publish the package from now on: the one of the last version that a person published. */
async function trust(
  tx: Transaction,
  packageId: i64,
  { publisher }: Unpacked,
  account: string,
): Promise<void> {
  if (publisher === null) {
    await tx.sql`delete from publishers where package = ${packageId}`.exec();
    return;
  }
  const { repository, workflow } = publisher;
  await tx.sql`
    insert into publishers (package, repository, workflow, declared_by)
    values (${packageId}, ${repository}, ${workflow}, ${account}::text::uuid)
    on conflict (package) do update set
      workflow = excluded.workflow, declared_by = excluded.declared_by,
      owner_id = case when lower(publishers.repository) = lower(excluded.repository)
        then publishers.owner_id end,
      repository = excluded.repository
  `.exec();
}

/** Makes a package say what its highest version says. */
async function refresh(tx: Transaction, packageId: i64): Promise<void> {
  const rows = await tx.sql<{ version: string }>`
    select version from versions where package = ${packageId} and not yanked
  `;
  const latest = highest(rows.map(({ version }) => version));
  await tx.sql`
    update packages p set latest = v.version, description = v.description, license = v.license,
      repository = v.repository, keywords = v.keywords, readme = v.readme, updated_at = now(),
      words = replace(p.name, '-', ' ') || ' ' || p.scope || ' ' || array_to_string(v.keywords, ' ')
    from versions v
    where p.id = ${packageId} and v.package = p.id and v.version = ${latest}
  `.exec();
  if (latest === null) {
    await tx.sql`update packages set latest = null where id = ${packageId}`.exec();
  }
}

/** Withdraws a version or brings it back. */
export async function yank(place: Place, yanked: boolean): Promise<void> {
  const { scope, name, version } = place;
  await transaction(async (tx) => {
    const found = await tx.sql<{ id: i64 }>`
      select id from packages where scope = ${scope} and name = ${name} for update
    `.maybeOne();
    const { rowsAffected } = await tx.sql`
      update versions set yanked = ${yanked}
      where package = ${found?.id ?? 0} and version = ${version}
    `.exec();
    if (found === undefined || rowsAffected === 0) {
      throw notFound(`\`${fullName(scope, name)}\` ${version}`);
    }
    await refresh(tx, found.id);
  });
}
