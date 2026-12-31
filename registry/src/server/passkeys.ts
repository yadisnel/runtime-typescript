// The passkeys of an account (WebAuthn), which are a second factor as the codes of an app are.
import {
  type AuthenticationResponseJSON,
  passkey,
  PasskeyError,
  policy,
  type PublicKeyCredentialCreationOptionsJSON,
  type PublicKeyCredentialRequestOptionsJSON,
  type RegistrationResponseJSON,
  type StoredCredential,
} from "rt:auth";
import { Bytes } from "rt:bytes";
import type { Ctx } from "rt:http";
import { i64, u32 } from "rt:num";
import { sql, transaction, type Transaction } from "rt:sql";
import type { Timestamp } from "rt:time";

import type { Visitor } from "./accounts.ts";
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

/** What somebody with a session may do with the passkeys of their account. The first second factor needs none before; the
 * others do. */
export const secondFactor = policy({
  add: ({ isProved }: Visitor, { hasApp, hasPasskey }: Factors) =>
    isProved || !hasApp && !hasPasskey,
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

/** What the browser needs to make a passkey. */
export async function invite(ctx: Ctx, { id, name }: Visitor): Promise<
  PublicKeyCredentialCreationOptionsJSON
> {
  const user = { id: Bytes.from(id), name, displayName: name };
  return await passkey.registrationOptions(ctx, user);
}

/** Keeps the passkey that the browser has made. */
export async function keep(
  ctx: Ctx,
  person: Visitor,
  label: string,
  answer: RegistrationResponseJSON,
): Promise<void> {
  const made = await checked(passkey.verifyRegistration(ctx, answer));
  await transaction(async (tx) => {
    if (await hasFactor(tx, person.id) && !person.isProved) {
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
  const allowCredentials = all.map(({ id }) =>
    Bytes.from(Uint8Array.fromBase64(id, { alphabet: "base64url" })));
  return await passkey.authenticationOptions(ctx, { allowCredentials });
}

function credentialOf(id: Bytes, row: PasskeyRow): StoredCredential {
  const algorithm = ALGORITHMS.find((one) => one === row.algorithm);
  if (algorithm === undefined) {
    throw new Error(`a passkey has the algorithm ${row.algorithm}`);
  }
  return {
    id,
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
  await transaction(async (tx) => {
    const row = await tx.sql<PasskeyRow>`
      select public_key, algorithm, sign_count, is_backup_eligible from passkeys
      where id = ${answer.rawId} and account = ${account}::text::uuid for update
    `.maybeOne();
    if (row === undefined) {
      throw unprocessable("the account does not have this passkey");
    }
    const id = Bytes.from(Uint8Array.fromBase64(answer.rawId, { alphabet: "base64url" }));
    const verified = passkey.verifyAuthentication(ctx, answer, credentialOf(id, row));
    const { newSignCount } = await checked(verified);
    await tx.sql`
      update passkeys set sign_count = ${i64(newSignCount)}, used_at = now()
      where id = ${answer.rawId}
    `.exec();
  });
}

/** Takes a passkey out of an account, which stays with a second factor. */
export async function remove(account: string, id: string): Promise<void> {
  await transaction(async (tx) => {
    // The account first, as who adds one does.
    await hasFactor(tx, account);
    await tx.sql`
      delete from passkeys where id = ${id} and account = ${account}::text::uuid
    `.exec();
    if (!await hasFactor(tx, account)) {
      throw conflict("an account needs a second factor");
    }
  });
}
