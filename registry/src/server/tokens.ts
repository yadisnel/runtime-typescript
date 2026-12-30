// The tokens of `rt` (061 FR-009, FR-012). The table has the SHA-256 of each one, so who reads it cannot use them.
import { hash, random } from "rt:crypto";
import type { Ctx } from "rt:http";
import { sql, type Transaction } from "rt:sql";
import { Duration, Timestamp } from "rt:time";
import { validate } from "rt:validate";

import { fullName } from "../lib/names.ts";
import type { WorkflowIdentity } from "../lib/provenance.ts";
import "./database.ts";
import { forbidden, unknownCaller } from "./problems.ts";

export type Action = "publish" | "yank";

/** Who a token is of: a person in a scope, or the run of a workflow for one package. */
export type Caller = {
  readonly kind: "person";
  readonly account: string;
  readonly scope: string;
  readonly actions: readonly string[];
} | {
    readonly kind: "workflow";
    readonly scope: string;
    readonly name: string;
    readonly identity: WorkflowIdentity;
  };

interface TokenRow {
  account: string | null;
  scope: string | null;
  package_scope: string | null;
  package_name: string | null;
  actions: string[];
  identity: string | null;
  is_member: boolean;
}

/** What a new token of a person may do. */
interface Grant {
  readonly account: string;
  readonly scope: string;
  readonly actions: readonly Action[];
  readonly days: i32;
  readonly label: string;
}

/** So that whoever finds a token in a repository knows what it opens. */
const PREFIX = "rtr_";
const BEARER = /^Bearer ([\x21-\x7e]+)$/i;
export const WORKFLOW_SECONDS = 900;
const UNKNOWN = "the registry does not know the token, or it has ended: run `rt login`";

function hashOf(token: string): string {
  return hash.sha256(token).toHex();
}

/** A secret and the hash that the table has of it. */
export function newSecret(prefix = ""): { secret: string; hash: string } {
  const secret = `${prefix}${random.token()}`;
  return { secret, hash: hashOf(secret) };
}

/** The hash of a secret that somebody shows. */
export function secretHash(secret: string): string {
  return hashOf(secret);
}

/** Makes the token of a person. */
export async function grant(tx: Transaction, given: Grant): Promise<string> {
  const { secret, hash: name } = newSecret(PREFIX);
  const { account, scope, actions, days, label } = given;
  const now = Timestamp.now();
  await tx.sql`
    insert into tokens (hash, id, account, scope, actions, label, created_at, expires_at)
    values (${name}, ${random.uuid()}, ${account}, ${scope}, ${[...actions]}, ${label}, ${now},
      ${now.add(Duration.days(days))})
  `.exec();
  return secret;
}

/** Makes the token of the run of a workflow, which publishes one package. */
export async function grantWorkflow(
  tx: Transaction,
  packageId: i64,
  identity: WorkflowIdentity,
): Promise<string> {
  const { secret, hash: name } = newSecret(PREFIX);
  const now = Timestamp.now();
  await tx.sql`
    insert into tokens (hash, id, package, actions, label, identity, created_at, expires_at)
    values (${name}, ${random.uuid()}, ${packageId}, ${["publish"]}, ${identity.workflow_ref},
      ${JSON.stringify(identity)}, ${now}, ${now.add(Duration.seconds(WORKFLOW_SECONDS))})
  `.exec();
  return secret;
}

/** The hash of the token of a request; null when it has none. */
function shown(ctx: Ctx): string | null {
  const [, token] = BEARER.exec(ctx.headers.get("authorization") ?? "") ?? [];
  return token === undefined ? null : hashOf(token);
}

function callerOf(row: TokenRow): Caller | null {
  const { account, scope, package_scope, package_name, actions, identity } = row;
  if (account !== null && scope !== null) {
    // Somebody who has left the scope has a token that does nothing in it.
    return { kind: "person", account, scope, actions: row.is_member ? actions : [] };
  }
  return package_scope === null || package_name === null || identity === null
    ? null
    : {
        kind: "workflow",
        scope: package_scope,
        name: package_name,
        identity: validate<WorkflowIdentity>(JSON.parse(identity)),
      };
}

/** Who makes a request. */
export async function caller(ctx: Ctx): Promise<Caller> {
  const name = shown(ctx);
  if (name === null) {
    throw unknownCaller("the request needs a token: run `rt login`");
  }
  const row = await sql<TokenRow>`
    update tokens t set used_at = now()
    where t.hash = ${name} and t.expires_at > now()
    returning t.account::text as account, t.scope, t.actions, t.identity,
      (select p.scope from packages p where p.id = t.package) as package_scope,
      (select p.name from packages p where p.id = t.package) as package_name,
      exists (select 1 from members m where m.scope = t.scope and m.account = t.account) as is_member
  `.maybeOne();
  const found = row === undefined ? null : callerOf(row);
  if (found === null) {
    throw unknownCaller(UNKNOWN);
  }
  return found;
}

/** Checks that somebody may do something with a package. */
export function authorize(who: Caller, action: Action, scope: string, name: string): void {
  const isAllowed = who.kind === "person"
    ? who.scope === scope && who.actions.includes(action)
    : action === "publish" && who.scope === scope && who.name === name;
  if (!isAllowed) {
    throw forbidden(`the token does not ${action} \`${fullName(scope, name)}\``);
  }
}

/** A token of a person, without what opens anything. */
export interface TokenInfo {
  id: string;
  scope: string;
  actions: string[];
  label: string;
  expires_at: Timestamp;
  /** When it was used, or when it was made if it never was. */
  seen_at: Timestamp;
  is_used: boolean;
}

/** The tokens of a person that still work, the last ones first. */
export async function tokensOf(account: string): Promise<TokenInfo[]> {
  return await sql<TokenInfo>`
    select id::text as id, scope, actions, label, expires_at,
      coalesce(used_at, created_at) as seen_at, used_at is not null as is_used
    from tokens where account = ${account}::text::uuid and expires_at > now()
    order by created_at desc, id
  `;
}

/** Cancels a token of a person. One that has ended needs nothing. */
export async function cancelOwn(account: string, id: string): Promise<void> {
  await sql`
    delete from tokens where account = ${account}::text::uuid and id::text = ${id}
  `.exec();
}

/** Cancels the token of a request. */
export async function cancel(ctx: Ctx): Promise<void> {
  const name = shown(ctx);
  const { rowsAffected } = await sql`
    delete from tokens where hash = ${name ?? ""} and expires_at > now()
  `.exec();
  if (rowsAffected === 0) {
    throw unknownCaller(UNKNOWN);
  }
}
