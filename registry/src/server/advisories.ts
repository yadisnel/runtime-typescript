// The advisories of the feed that `rt audit` reads (061 FR-006).
import { sql, type Transaction, transaction } from "rt:sql";
import { Timestamp } from "rt:time";
import type { MaxLength, MinLength } from "rt:validate";

import { fullName, partsOf } from "../lib/names.ts";
import { isRequirement, parseVersion } from "../lib/versions.ts";
import "./database.ts";
import { notFound, unprocessable } from "./problems.ts";

export type Severity = "low" | "medium" | "high" | "critical";

export interface Advisory {
  id: string;
  package: string;
  affected: string;
  fixed?: string | undefined;
  severity: Severity;
  description: string;
}

/** What an administrator writes of a problem. */
export interface NewAdvisory {
  package: string;
  affected: string;
  fixed?: string | undefined;
  severity: Severity;
  description: string & MinLength<1> & MaxLength<4000>;
}

/** What an administrator changes. */
export interface AdvisoryChange extends NewAdvisory {
  withdrawn?: boolean;
}

interface AdvisoryRow {
  id: string;
  /** The two are null when the problem is of rt itself. */
  scope: string | null;
  name: string | null;
  affected: string;
  fixed: string | null;
  severity: Severity;
  description: string;
}

/** The name of the toolchain in the feed. No package has it, for theirs have a scope. */
export const TOOLCHAIN = "rt";
const DIGITS = 4;
/** The number that the transactions which give a number to an advisory lock. */
const NUMBERING = 6_106;

function shown({ id, scope, name, affected, fixed, severity, description }: AdvisoryRow): Advisory {
  return {
    id,
    package: scope === null || name === null ? TOOLCHAIN : fullName(scope, name),
    affected,
    fixed: fixed ?? undefined,
    severity,
    description,
  };
}

/** The advisories of the feed, or those of it that are new or changed from an instant on. */
export async function feed(since: Timestamp | null): Promise<Advisory[]> {
  const rows = await sql<AdvisoryRow>`
    select a.id, p.scope, p.name, a.affected, a.fixed, a.severity, a.description
    from advisories a left join packages p on p.id = a.package
    where not a.is_withdrawn and a.updated_at >= ${since ?? Timestamp.fromEpochSeconds(0)}
    order by a.id
  `;
  return rows.map(shown);
}

const PAGE: i32 = 20;
const LAST_PAGE: i32 = 500;

/** A page of the advisories, the last ones first. */
export async function listed(severity: Severity | null, page: i32): Promise<
  { total: i64; page: i32; advisories: Advisory[] }
> {
  const at = page < 1 ? 1 : page > LAST_PAGE ? LAST_PAGE : page;
  const wanted = severity ?? "";
  const { total } = await sql<{ total: i64 }>`
    select count(*) as total from advisories
    where not is_withdrawn and (${wanted} = '' or severity = ${wanted})
  `.one();
  const rows = await sql<AdvisoryRow>`
    select a.id, p.scope, p.name, a.affected, a.fixed, a.severity, a.description
    from advisories a left join packages p on p.id = a.package
    where not a.is_withdrawn and (${wanted} = '' or a.severity = ${wanted})
    order by a.created_at desc, a.id desc limit ${PAGE} offset ${(at - 1) * PAGE}
  `;
  return { total, page: at, advisories: rows.map(shown) };
}

/** An advisory of the feed. */
export async function one(id: string): Promise<Advisory> {
  const row = await sql<AdvisoryRow>`
    select a.id, p.scope, p.name, a.affected, a.fixed, a.severity, a.description
    from advisories a left join packages p on p.id = a.package
    where a.id = ${id} and not a.is_withdrawn
  `.maybeOne();
  if (row === undefined) {
    throw notFound(`the advisory ${id}`);
  }
  return shown(row);
}

/** The advisories of a package. */
export async function advisoriesOf(scope: string, name: string): Promise<Advisory[]> {
  const rows = await sql<AdvisoryRow>`
    select a.id, p.scope, p.name, a.affected, a.fixed, a.severity, a.description
    from advisories a join packages p on p.id = a.package
    where p.scope = ${scope} and p.name = ${name} and not a.is_withdrawn
    order by a.created_at desc, a.id desc
  `;
  return rows.map(shown);
}

/** Checks what an administrator writes, and gives the package; null for the toolchain. */
async function packageOf(tx: Transaction, written: NewAdvisory): Promise<i64 | null> {
  const { affected, fixed } = written;
  if (!isRequirement(affected)) {
    throw unprocessable(`\`affected\` is not a requirement: \`${affected}\``);
  }
  if (fixed !== undefined && parseVersion(fixed) === null) {
    throw unprocessable(`\`fixed\` is not a version: \`${fixed}\``);
  }
  if (written.package === TOOLCHAIN) {
    return null;
  }
  const { scope, name } = partsOf(written.package) ?? { scope: "", name: "" };
  const found = await tx.sql<{ id: i64 }>`
    select id from packages where scope = ${scope} and name = ${name}
  `.maybeOne();
  if (found === undefined) {
    throw notFound(`\`${written.package}\``);
  }
  return found.id;
}

/** Adds an advisory with the next number of the year. */
export async function add(written: NewAdvisory, account: string): Promise<Advisory> {
  return await transaction(async (tx) => {
    const packageId = await packageOf(tx, written);
    await tx.sql`select pg_advisory_xact_lock(${NUMBERING})::text`.exec();
    const start = `RTSA-${Timestamp.now().toString().slice(0, 4)}-`;
    const { last } = await tx.sql<{ last: i64 }>`
      select coalesce(max(substr(id, ${start.length + 1})::bigint), 0) as last
      from advisories where starts_with(id, ${start})
    `.one();
    const id = `${start}${String(last + 1).padStart(DIGITS, "0")}`;
    const { package: name, affected, fixed, severity, description } = written;
    await tx.sql`
      insert into advisories (id, package, affected, fixed, severity, description, written_by)
      values (${id}, ${packageId}, ${affected}, ${fixed}, ${severity}, ${description},
        ${account}::text::uuid)
    `.exec();
    return { id, package: name, affected, severity, description, fixed };
  });
}

/** Changes an advisory, or takes it out of the feed. */
export async function change(id: string, written: AdvisoryChange): Promise<Advisory> {
  return await transaction(async (tx) => {
    const packageId = await packageOf(tx, written);
    const { package: name, affected, fixed, severity, description, withdrawn = false } = written;
    const { rowsAffected } = await tx.sql`
      update advisories set package = ${packageId}, affected = ${affected}, fixed = ${fixed},
        severity = ${severity}, description = ${description}, is_withdrawn = ${withdrawn},
        updated_at = now()
      where id = ${id}
    `.exec();
    if (rowsAffected === 0) {
      throw notFound(`the advisory ${id}`);
    }
    return { id, package: name, affected, severity, description, fixed };
  });
}
