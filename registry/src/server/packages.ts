// What the registry says of its packages (061, `GET /api/v1/packages/…` and `GET /api/v1/search`).
import { base64, hex } from "rt:encoding";
import { sql } from "rt:sql";
import type { Timestamp } from "rt:time";

import { fullName } from "../lib/names.ts";
import { digestOf, instant, type Provenance, type Signature } from "../lib/seal.ts";
import { compareVersions, parseVersion } from "../lib/versions.ts";
import "./database.ts";
import { keyOf, read, type Stored } from "./objects.ts";
import { notFound } from "./problems.ts";
import type { Place } from "./publish.ts";
import type { Target } from "./sandbox.ts";

interface VersionInfo {
  version: string;
  checksum: string;
  rt: string;
  dependencies: unknown;
  yanked: boolean;
  published: string;
  provenance: Provenance;
  signature: Signature;
}

interface PackageInfo {
  name: string;
  description: string;
  license: string;
  readme: string;
  versions: VersionInfo[];
}

interface PackageRow {
  id: i64;
  description: string;
  license: string;
  readme: string;
}

interface VersionRow {
  version: string;
  checksum: string;
  rt: string;
  dependencies: string;
  yanked: boolean;
  published_at: Timestamp;
  provenance: Provenance;
  signer: string;
  signature: string;
}

interface Found {
  name: string;
  description: string;
  version: string;
  published: string;
}

interface FoundRow {
  scope: string;
  name: string;
  description: string;
  latest: string;
  published_at: Timestamp;
}

const PAGE: i32 = 20;
const LAST_PAGE: i32 = 500;

/** The highest version first. */
function byVersion(a: VersionInfo, b: VersionInfo): number {
  const [first, second] = [parseVersion(a.version), parseVersion(b.version)];
  return first === null || second === null ? 0 : compareVersions(second, first);
}

function infoOf(row: VersionRow): VersionInfo {
  return {
    version: row.version,
    checksum: row.checksum,
    rt: row.rt,
    dependencies: JSON.parse(row.dependencies),
    yanked: row.yanked,
    published: instant(row.published_at),
    provenance: row.provenance,
    signature: { key: row.signer, value: row.signature },
  };
}

/** A package with all its versions, those withdrawn too, because a lock may have them. */
export async function describe(scope: string, name: string): Promise<PackageInfo> {
  const found = await sql<PackageRow>`
    select id, description, license, readme from packages
    where scope = ${scope} and name = ${name}
  `.maybeOne();
  if (found === undefined) {
    throw notFound(`\`${fullName(scope, name)}\``);
  }
  const rows = await sql<VersionRow>`
    select version, checksum, rt, dependencies::text as dependencies, yanked, published_at,
      provenance, signer, signature
    from versions where package = ${found.id}
  `;
  const { description, license, readme } = found;
  const versions = rows.map(infoOf).toSorted(byVersion);
  return { name: fullName(scope, name), description, license, readme, versions };
}

/** The archive of a version, also of one that was withdrawn. */
export async function archiveOf({ scope, name, version }: Place): Promise<Stored> {
  const found = await sql<{ checksum: string; size: i64 }>`
    select v.checksum, v.size from versions v join packages p on p.id = v.package
    where p.scope = ${scope} and p.name = ${name} and v.version = ${version}
  `.maybeOne();
  if (found === undefined) {
    throw notFound(`\`${fullName(scope, name)}\` ${version}`);
  }
  return { ...found, key: keyOf("archives", found.checksum) };
}

/** An IR and its signature. */
interface Sealed extends Stored {
  readonly seal: string;
}

/** The IR that the reference build of a version left for a target and a toolchain. */
export async function irOf(
  { scope, name, version }: Place,
  target: Target,
  toolchain: string,
): Promise<Sealed> {
  const found = await sql<Sealed>`
    select b.ir_key as key, b.ir_checksum as checksum, b.ir_size as size, b.ir_seal as seal
    from builds b join versions v on v.id = b.version join packages p on p.id = v.package
    where p.scope = ${scope} and p.name = ${name} and v.version = ${version}
      and b.target = ${target} and b.toolchain = ${toolchain} and b.state = 'passed'
      and b.ir_key is not null
  `.maybeOne();
  if (found === undefined) {
    throw notFound(
      `a build of \`${fullName(scope, name)}\` ${version} for ${target}, ${toolchain}`,
    );
  }
  return found;
}

/** An object that never changes, as its answer. */
export async function sent(object: Stored, type: string, digest = false): Promise<Response> {
  const { body, size } = await read(object.key);
  const headers = new Headers([
    ["content-type", type],
    ["content-length", String(size)],
    ["cache-control", "public, max-age=31536000, immutable"],
    ["etag", `"${object.checksum}"`],
    ["x-content-type-options", "nosniff"],
  ]);
  if (digest) {
    headers.set("repr-digest", digestField(object.checksum));
  }
  return new Response(body, { headers });
}

/** The checksum of an object as RFC 9530 writes it. */
function digestField(checksum: string): string {
  return `sha-256=:${base64.encode(hex.decode(digestOf(checksum)))}:`;
}

interface FoundPage {
  total: i64;
  rows: FoundRow[];
}

/** The last packages that were published. */
async function latest(offset: i32): Promise<FoundPage> {
  const { total } = await sql<{ total: i64 }>`
    select count(*) as total from packages where latest is not null
  `.one();
  const rows = await sql<FoundRow>`
    select p.scope, p.name, p.description, p.latest, v.published_at
    from packages p join versions v on v.package = p.id and v.version = p.latest
    order by v.published_at desc, p.id
    limit ${PAGE} offset ${offset}
  `;
  return { total, rows };
}

/** The packages that fit some words: those of the names and the keywords as they are, and the others by their root. */
async function fitting(words: string, offset: i32): Promise<FoundPage> {
  const { total } = await sql<{ total: i64 }>`
    select count(*) as total
    from packages p,
      (select websearch_to_tsquery('simple', ${words}) || websearch_to_tsquery('english', ${words})
        as wanted) q
    where p.latest is not null and p.search @@ q.wanted
  `.one();
  const rows = await sql<FoundRow>`
    select p.scope, p.name, p.description, p.latest, v.published_at
    from (select websearch_to_tsquery('simple', ${words}) || websearch_to_tsquery('english', ${words})
        as wanted) q
      join packages p on p.search @@ q.wanted
      join versions v on v.package = p.id and v.version = p.latest
    order by ts_rank(p.search, q.wanted) desc, v.published_at desc, p.id
    limit ${PAGE} offset ${offset}
  `;
  return { total, rows };
}

/** The packages that fit a text best, or the last ones that were published for an empty text. */
export async function search(text: string, page: i32): Promise<
  { total: i64; page: i32; packages: Found[] }
> {
  const words = text.trim();
  const at = page < 1 ? 1 : page > LAST_PAGE ? LAST_PAGE : page;
  const offset = (at - 1) * PAGE;
  const { total, rows } = words === "" ? await latest(offset) : await fitting(words, offset);
  const packages = rows.map(({ scope, name, description, latest: version, published_at }) => ({
    name: fullName(scope, name),
    description,
    version,
    published: instant(published_at),
  }));
  return { total, page: at, packages };
}
