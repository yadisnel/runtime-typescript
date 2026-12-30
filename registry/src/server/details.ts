// What the page of a package shows besides what `rt` asks for: where a version was built and its documentation (061 FR-003,
// FR-010).
import { base64 } from "rt:encoding";
import { sql } from "rt:sql";
import { Timestamp } from "rt:time";
import { tryValidate, validate } from "rt:validate";

import { fullName } from "../lib/names.ts";
import type { Envelope } from "../lib/seal.ts";
import "./database.ts";
import { read } from "./objects.ts";
import { notFound } from "./problems.ts";
import type { Place } from "./publish.ts";

export interface Build {
  target: string;
  toolchain: string;
  state: "queued" | "running" | "passed" | "failed";
  tests: "passed" | "failed" | "none" | null;
  /** The end of what it wrote, only when it failed. */
  log: string;
}

interface Dependency {
  name: string;
  range: string;
}

/** Where a workflow built a version. */
export interface Source {
  readonly commit: string;
  /** The page of the commit. */
  readonly address: string;
  /** The page of the run. */
  readonly run: string;
}

export interface Details {
  readonly repository: string;
  readonly keywords: readonly string[];
  readonly dependencies: readonly Dependency[];
  readonly builds: readonly Build[];
  readonly source: Source | null;
  readonly hasDocs: boolean;
}

/** An item of the `doc.json` that `rt doc` writes (062). */
export interface DocItem {
  readonly name: string;
  readonly kind: string | null;
  readonly signature: string;
  readonly text: string;
  readonly params: readonly DocNote[];
  readonly returns: string | null;
  readonly throws: readonly { readonly type: string | null; readonly text: string }[];
  readonly examples: readonly string[];
  readonly deprecated: string | null;
  readonly from: string | null;
  readonly members: readonly DocItem[];
}

export interface DocNote {
  readonly name: string;
  readonly text: string;
}

export interface DocModule {
  readonly name: string;
  readonly path: string;
  readonly text: string;
  readonly items: readonly DocItem[];
}

interface Documentation {
  readonly modules: readonly DocModule[];
}

/** What the page reads of a statement of the registry. */
interface Statement {
  readonly predicate: {
    readonly buildDefinition: {
      readonly resolvedDependencies: readonly {
        readonly uri: string;
        readonly digest: { readonly gitCommit?: string };
      }[];
    };
    readonly runDetails: { readonly metadata: { readonly invocationId?: string } };
  };
}

interface AboutRow {
  id: i64;
  repository: string;
  keywords: string[];
  provenance: string;
  envelope: string;
  has_docs: boolean;
}

const VERIFIED = "verified";
const GITHUB = "https://github.com/";
/** The address of a commit in a statement: `git+https://github.com/org/repo@refs/tags/v1`. */
const SOURCE = /^git\+(https:\/\/github\.com\/[\w.-]+\/[\w.-]+)@/;
const LOG_END = 4_000;

/** Where a version comes from, as the statement that the registry signed says. */
function sourceOf(envelope: string): Source | null {
  const { payload } = validate<Envelope>(JSON.parse(envelope));
  const { predicate } = validate<Statement>(JSON.parse(base64.decode(payload).toText()));
  const [from] = predicate.buildDefinition.resolvedDependencies;
  const [, repository] = SOURCE.exec(from?.uri ?? "") ?? [];
  const commit = from?.digest.gitCommit;
  const run = predicate.runDetails.metadata.invocationId;
  if (repository === undefined || commit === undefined || run === undefined) {
    return null;
  }
  return run.startsWith(GITHUB) ? { commit, address: `${repository}/commit/${commit}`, run } : null;
}

/** The details of a version. */
export async function detailsOf({ scope, name, version }: Place): Promise<Details> {
  const row = await sql<AboutRow>`
    select v.id, v.repository, v.keywords, v.provenance,
      (select a.envelope from attestations a where a.version = v.id order by a.id limit 1) as envelope,
      exists (select 1 from documents d where d.version = v.id) as has_docs
    from versions v join packages p on p.id = v.package
    where p.scope = ${scope} and p.name = ${name} and v.version = ${version}
  `.maybeOne();
  if (row === undefined) {
    throw notFound(`\`${fullName(scope, name)}\` ${version}`);
  }
  const dependencies = await sql<Dependency>`
    select d.key as name, d.value as range
    from versions v, jsonb_each_text(v.dependencies) d where v.id = ${row.id} order by d.key
  `;
  const builds = await sql<Build>`
    select target, toolchain, state, tests,
      case when state = 'failed' then right(log, ${LOG_END}) else '' end as log
    from builds where version = ${row.id} order by target desc, toolchain desc
  `;
  return {
    repository: row.repository,
    keywords: row.keywords,
    dependencies,
    builds,
    source: row.provenance === VERIFIED ? sourceOf(row.envelope) : null,
    hasDocs: row.has_docs,
  };
}

/** The modules of the documentation of a version; null while its build has not ended. */
export async function docsOf({ scope, name, version }: Place): Promise<
  readonly DocModule[] | null
> {
  const row = await sql<{ json_key: string | null }>`
    select (select d.json_key from documents d where d.version = v.id) as json_key
    from versions v join packages p on p.id = v.package
    where p.scope = ${scope} and p.name = ${name} and v.version = ${version}
  `.maybeOne();
  if (row === undefined) {
    throw notFound(`\`${fullName(scope, name)}\` ${version}`);
  }
  if (row.json_key === null) {
    return null;
  }
  const { body } = await read(row.json_key);
  const written: unknown = JSON.parse(await new Response(body).text());
  // The build of the package wrote it, which may have written anything.
  return tryValidate<Documentation>(written).unwrapOr({ modules: [] }).modules;
}

/** An instant that the registry wrote. */
export function instantOf(text: string): Timestamp {
  return Timestamp.parse(text);
}
