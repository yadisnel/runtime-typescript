// The passkeys of an account (WebAuthn), which are a second factor as the codes of an app are.
import {
  type AuthenticationResponseJSON,
  passkey,
  PasskeyError,
  type Passkeys,
  policy,
  type PublicKeyCredentialCreationOptionsJSON,
  type PublicKeyCredentialRequestOptionsJSON,
  type RegistrationResponseJSON,
  type StoredCredential,
} from "rt:auth";
import { Bytes } from "rt:bytes";
import type { Ctx } from "rt:http";
import { i64, u32 } from "rt:num";
import { database, sql, transaction, type Transaction } from "rt:sql";
import type { Timestamp } from "rt:time";

import { settings } from "../config.ts";
import { sessions, type Visitor } from "./accounts.ts";
import "./database.ts";
import { conflict, forbidden, unprocessable } from "./problems.ts";
import { isConfirmed } from "./second_factor.ts";

/** What an account shows its second factor with. */
interface Factors {
  readonly hasApp: boolean;
  readonly hasPasskey: boolean;
}

export interface PasskeyInfo {
  id: string;
  label: string;
  /** When it was used last, or when it was added. */
  seen_at: Timestamp;
  is_used: boolean;
}

interface PasskeyRow {
  public_key: string;
  algorithm: string;
  sign_count: i64;
  is_backup_eligible: boolean;
}

const ALGORITHMS: readonly StoredCredential["algorithm"][] = ["ES256", "EdDSA", "RS256"];

/** The passkeys of an account, the oldest first. */
export async function passkeysOf(account: string): Promise<PasskeyInfo[]> {
  return await sql<PasskeyInfo>`
    select id, label, coalesce(used_at, created_at) as seen_at, used_at is not null as is_used
    from passkeys where account = ${account}::text::uuid order by created_at, id
  `;
}

export async function factorsOf(account: string): Promise<Factors> {
  const [hasApp, passkeys] = await Promise.all([isConfirmed(account), passkeysOf(account)]);
  return { hasApp, hasPasskey: passkeys.length > 0 };
}

/** Whether somebody may add a second factor: with one that they have just shown or, when the account has none, with a
 * sign-in of just before. */
function mayAdd({ isFresh, isRecent }: Visitor, hasOne: boolean): boolean {
  return isFresh || isRecent && !hasOne;
}

/** What somebody with a session may do with the passkeys of their account. */
export const secondFactor = policy({
  add: (person: Visitor, { hasApp, hasPasskey }: Factors) => mayAdd(person, hasApp || hasPasskey),
  show: (_: Visitor, { hasPasskey }: Factors) => hasPasskey,
});

/** Whether an account has a second factor. What else changes them waits until `tx` ends. */
async function hasFactor(tx: Transaction, account: string): Promise<boolean> {
  await tx.sql`select id from accounts where id = ${account}::text::uuid for update`.exec();
  const { has } = await tx.sql<{ has: boolean }>`
    select exists (select 1 from passkeys where account = ${account}::text::uuid)
      or exists (select 1 from authenticators where account = ${account}::text::uuid and is_confirmed) as has
  `.one();
  return has;
}

/** Does `ceremony`, whose wrong answers are of the browser. */
async function checked<T>(ceremony: Promise<T>): Promise<T> {
  try {
    return await ceremony;
  } catch (error) {
    if (error instanceof PasskeyError) {
      throw unprocessable(error.message);
    }
    throw error;
  }
}

interface Current {
  readonly sessions: ReturnType<typeof sessions>;
  readonly passkeys: Passkeys;
}

let current: Current | undefined;

/** The passkeys of the site of the settings, whose questions are in the database with the sessions. */
export function site(): Passkeys {
  const now = sessions();
  if (current === undefined || current.sessions !== now) {
    const { origin } = new URL(settings().address);
    current = {
      sessions: now,
      passkeys: passkey.server({ origin, session: now, store: database() }),
    };
  }
  return current.passkeys;
}

/** What the browser needs to make a passkey. */
export async function invite(ctx: Ctx, { id, name }: Visitor): Promise<
  PublicKeyCredentialCreationOptionsJSON
> {
  const user = { id: Bytes.from(id), name, displayName: name };
  return await site().registrationOptions(ctx, user);
}

/** Keeps the passkey that the browser has made. */
export async function keep(
  ctx: Ctx,
  person: Visitor,
  label: string,
  answer: RegistrationResponseJSON,
): Promise<void> {
  const made = await checked(site().verifyRegistration(ctx, answer));
  await transaction(async (tx) => {
    if (!mayAdd(person, await hasFactor(tx, person.id))) {
      throw forbidden("this needs your second factor");
    }
    const { rowsAffected } = await tx.sql`
      insert into passkeys (id, account, label, public_key, algorithm, sign_count, is_backup_eligible)
      values (${made.id.toBase64(true)}, ${person.id}::text::uuid, ${label}, ${made.publicKey},
        ${made.algorithm}, ${i64(made.signCount)}, ${made.isBackupEligible})
      on conflict (id) do nothing
    `.exec();
    if (rowsAffected === 0) {
      throw conflict("somebody has this passkey");
    }
  });
}

/** What the browser needs to use one of the passkeys of an account. */
export async function question(ctx: Ctx, account: string): Promise<
  PublicKeyCredentialRequestOptionsJSON
> {
  const all = await passkeysOf(account);
  const allowCredentials = all.map(({ id }) => bytesOf(id));
  return await site().authenticationOptions(ctx, { allowCredentials });
}

function bytesOf(id: string): Bytes {
  return Bytes.from(Uint8Array.fromBase64(id, { alphabet: "base64url" }));
}

function credentialOf(id: string, row: PasskeyRow): StoredCredential {
  const algorithm = ALGORITHMS.find((one) => one === row.algorithm);
  if (algorithm === undefined) {
    throw new Error(`a passkey has the algorithm ${row.algorithm}`);
  }
  return {
    id: bytesOf(id),
    algorithm,
    publicKey: row.public_key,
    signCount: u32(row.sign_count),
    aaguid: "",
    transports: [],
    isBackupEligible: row.is_backup_eligible,
    isBackedUp: false,
  };
}

/** Checks the answer of a passkey of an account. */
export async function use(ctx: Ctx, account: string, answer: AuthenticationResponseJSON): Promise<
  void
> {
  const row = await sql<PasskeyRow>`
    select public_key, algorithm, sign_count, is_backup_eligible from passkeys
    where id = ${answer.rawId} and account = ${account}::text::uuid
  `.maybeOne();
  const known = row === undefined ? undefined : credentialOf(answer.rawId, row);
  const { newSignCount } = await checked(site().verifyAuthentication(ctx, answer, known));
  const count = i64(newSignCount);
  // Of two answers with one count, one is of a copy.
  const { rowsAffected } = await sql`
    update passkeys set sign_count = ${count}, used_at = now()
    where id = ${answer.rawId} and account = ${account}::text::uuid
      and (sign_count < ${count} or sign_count = 0 and ${count} = 0)
  `.exec();
  if (rowsAffected === 0) {
    throw unprocessable("the passkey has just been used or taken out");
  }
}

/** Takes a passkey out of an account, which stays with a second factor. Gives its name; null when it is not there. */
export async function remove(account: string, id: string): Promise<string | null> {
  return await transaction(async (tx) => {
    // The account first, as who adds one does.
    await hasFactor(tx, account);
    const gone = await tx.sql<{ label: string }>`
      delete from passkeys where id = ${id} and account = ${account}::text::uuid returning label
    `.maybeOne();
    if (!await hasFactor(tx, account)) {
      throw conflict("an account needs a second factor");
    }
    return gone?.label ?? null;
  });
}
