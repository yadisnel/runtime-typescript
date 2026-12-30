// The scopes and who is in them (061 FR-009, FR-012).
import { sql, type Transaction, transaction } from "rt:sql";

import { isReserved, isWord, skeleton } from "../lib/names.ts";
import { isTaken } from "./database.ts";
import { conflict, forbidden, notFound, unprocessable } from "./problems.ts";

export type Role = "owner" | "publisher";

export interface Membership {
  readonly scope: string;
  readonly role: Role;
}

/** Somebody who is in a scope. */
export interface Member {
  id: string;
  name: string;
  email: string | null;
  role: Role;
}

const OWNER: Role = "owner";

/** Makes a scope whose owner is an account. */
export async function create(name: string, account: string): Promise<void> {
  if (!isWord(name)) {
    throw unprocessable(
      "a scope starts with a letter and has only lower case letters, digits and hyphens, 64 at most",
    );
  }
  if (isReserved(name)) {
    throw forbidden(`\`${name}\` belongs to rt`);
  }
  try {
    await transaction(async (tx) => {
      await tx.sql`
        insert into scopes (name, skeleton, created_by)
        values (${name}, ${skeleton(name)}, ${account}::text::uuid)
      `.exec();
      await tx.sql`
        insert into members (scope, account, role)
        values (${name}, ${account}::text::uuid, ${OWNER})
      `.exec();
    });
  } catch (error) {
    throw isTaken(error)
      ? conflict(`the registry has \`${name}\`, or a scope that looks like it`)
      : error;
  }
}

/** The scopes of an account. */
export async function scopesOf(account: string): Promise<Membership[]> {
  return await sql<Membership>`
    select scope, role from members where account = ${account}::text::uuid order by scope
  `;
}

/** Who is in the scope of one of its members. */
export async function membersOf(scope: string, by: string): Promise<Member[]> {
  const members = await sql<Member>`
    select a.id::text as id, a.name, a.email, m.role
    from members m join accounts a on a.id = m.account
    where m.scope = ${scope} order by a.name, a.id
  `;
  if (!members.some(({ id }) => id === by)) {
    throw notFound(`a scope \`${scope}\` that you are in`);
  }
  return members;
}

async function mustOwn(tx: Transaction, scope: string, account: string): Promise<void> {
  // The rows of the owners are locked, so two of them cannot leave at once.
  const owners = await tx.sql<{ account: string }>`
    select account::text as account from members where scope = ${scope} and role = ${OWNER} for update
  `;
  if (!owners.some((owner) => owner.account === account)) {
    throw forbidden(`only an owner of \`${scope}\` changes its members`);
  }
}

async function mustHaveOwner(tx: Transaction, scope: string): Promise<void> {
  const owner = await tx.sql<{ account: string }>`
    select account::text as account from members where scope = ${scope} and role = ${OWNER} limit 1
  `.maybeOne();
  if (owner === undefined) {
    throw conflict(`\`${scope}\` needs an owner`);
  }
}

/** Puts the account with an address in a scope, or gives it another role. */
export async function setMember(scope: string, by: string, email: string, role: Role): Promise<
  void
> {
  await transaction(async (tx) => {
    await mustOwn(tx, scope, by);
    const { rowsAffected } = await tx.sql`
      insert into members (scope, account, role)
      select ${scope}, id, ${role} from accounts where email = ${email.toLowerCase()}
      on conflict (scope, account) do update set role = excluded.role
    `.exec();
    if (rowsAffected === 0) {
      throw notFound(`an account with the address ${email}`);
    }
    await mustHaveOwner(tx, scope);
  });
}

/** Takes an account out of a scope. Its tokens do nothing there from then on. */
export async function removeMember(scope: string, by: string, account: string): Promise<void> {
  await transaction(async (tx) => {
    if (by !== account) {
      await mustOwn(tx, scope, by);
    }
    await tx.sql`
      select account::text from members where scope = ${scope} and role = ${OWNER} for update
    `.exec();
    await tx.sql`
      delete from members where scope = ${scope} and account = ${account}::text::uuid
    `.exec();
    await tx.sql`
      delete from tokens where scope = ${scope} and account = ${account}::text::uuid
    `.exec();
    await mustHaveOwner(tx, scope);
  });
}
