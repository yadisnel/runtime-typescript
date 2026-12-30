// The provenance of the versions (061 FR-010): the statement that the registry made with each upload, and the one that the
// workflow adds.
import { sql, transaction } from "rt:sql";
import { Timestamp } from "rt:time";
import { tryValidate, validate } from "rt:validate";

import { fullName } from "../lib/names.ts";
import { type GivenStatement, runOf, statementProblem } from "../lib/provenance.ts";
import { type Envelope, envelopeOf } from "../lib/seal.ts";
import "./database.ts";
import { currentSigner, maySign } from "./keys.ts";
import { badRequest, busy, conflict, forbidden, notFound, unprocessable } from "./problems.ts";
import type { Place } from "./publish.ts";
import type { Caller } from "./tokens.ts";

interface VersionRow {
  id: i64;
  checksum: string;
  run: string | null;
}

/** Those that a version may have, so that a run does not fill the table. */
const MOST = 5;

/** The statements of a version, the one of the registry first. */
export async function statementsOf({ scope, name, version }: Place): Promise<Envelope[]> {
  const rows = await sql<{ envelope: string }>`
    select a.envelope from attestations a join versions v on v.id = a.version
      join packages p on p.id = v.package
    where p.scope = ${scope} and p.name = ${name} and v.version = ${version}
    order by a.id
  `;
  if (rows.length === 0) {
    throw notFound(`\`${fullName(scope, name)}\` ${version}`);
  }
  return rows.map(({ envelope }) => validate<Envelope>(JSON.parse(envelope)));
}

/** What the registry checks of a statement. The rest of it goes signed as it came. */
function statementIn(text: string): GivenStatement {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    throw badRequest("the statement is not JSON");
  }
  return tryValidate<GivenStatement>(value).unwrapOrElse(() => {
    throw unprocessable("the statement is not one of in-toto with the provenance of SLSA");
  });
}

/** Signs the statement that the workflow which published a version makes of it. */
export async function attest(place: Place, statement: string, caller: Caller): Promise<Envelope> {
  const { scope, name, version } = place;
  if (caller.kind !== "workflow") {
    throw forbidden("only the workflow that published a version says more of its provenance");
  }
  const { identity } = caller;
  const given = statementIn(statement);
  return await transaction(async (tx) => {
    const row = await tx.sql<VersionRow>`
      select v.id, v.checksum, v.run from versions v join packages p on p.id = v.package
      where p.scope = ${scope} and p.name = ${name} and v.version = ${version} for update of v
    `.maybeOne();
    if (row === undefined) {
      throw notFound(`\`${fullName(scope, name)}\` ${version}`);
    }
    if (row.run !== runOf(identity)) {
      throw forbidden(`another run published \`${fullName(scope, name)}\` ${version}`);
    }
    const problem = statementProblem(given, row.checksum, identity);
    if (problem !== null) {
      throw unprocessable(problem);
    }
    const { count } = await tx.sql<{ count: i64 }>`
      select count(*) as count from attestations where version = ${row.id}
    `.one();
    if (count >= MOST) {
      throw conflict(`a version has ${MOST} statements at most`);
    }
    if (!await maySign(tx, Timestamp.now())) {
      throw busy("the registry is changing its key: try again");
    }
    const envelope = envelopeOf(currentSigner(), statement);
    await tx.sql`
      insert into attestations (version, envelope) values (${row.id}, ${JSON.stringify(envelope)})
    `.exec();
    return envelope;
  });
}
