// The codes of an authenticator app (061 FR-012, RFC 6238).
import { totp } from "rt:auth";
import { Bytes } from "rt:bytes";
import { aead, CryptoError, hash, kdf, random } from "rt:crypto";
import { sql, transaction } from "rt:sql";
import { Duration, Timestamp } from "rt:time";

import { settings } from "../config.ts";
import "./database.ts";
import { conflict } from "./problems.ts";

type Verdict = "right" | "wrong" | "blocked" | "none";

interface AuthenticatorRow {
  secret: string;
  used: string[];
  failures: i32;
  is_blocked: boolean;
}

const ISSUER = "rt registry";
const SECRET_LENGTH = 20;
const KEY_LENGTH = 32;
const KEY_USE = "rt-registry second factor";
const MOST_FAILURES = 5;
const BLOCK = Duration.minutes(15);

/** The key that seals the secrets, which the settings give. */
function key(): Bytes {
  return kdf.hkdf("sha256", Bytes.from(settings().secret), Bytes.empty(), KEY_USE, KEY_LENGTH);
}

/** Starts the second factor of an account and gives the address that its app reads. A confirmed one stays as it is. */
export async function begin(account: string, name: string): Promise<string> {
  const secret = random.bytes(SECRET_LENGTH);
  const { rowsAffected } = await sql`
    insert into authenticators (account, secret)
    values (${account}::text::uuid, ${aead.seal(key(), secret)})
    on conflict (account) do update set secret = excluded.secret, failures = 0
    where not authenticators.is_confirmed
  `.exec();
  if (rowsAffected === 0) {
    throw conflict("the account has a second factor");
  }
  return totp.uri(secret, name, ISSUER);
}

/** Whether an account has a second factor that works. */
export async function isConfirmed(account: string): Promise<boolean> {
  const row = await sql<{ is_confirmed: boolean }>`
    select is_confirmed from authenticators where account = ${account}::text::uuid
  `.maybeOne();
  return row?.is_confirmed ?? false;
}

function isRight(sealed: string, code: string): boolean {
  try {
    return totp.verify(aead.open(key(), sealed), code);
  } catch (error) {
    if (error instanceof CryptoError) {
      throw new Error("a second factor was sealed with another APP_SECRET", { cause: error });
    }
    throw error;
  }
}

/** Checks a code, which is good once. The first right one confirms the second factor. */
export async function check(account: string, code: string): Promise<Verdict> {
  return await transaction<Verdict>(async (tx) => {
    const row = await tx.sql<AuthenticatorRow>`
      select secret, case when used_at > now() - interval '2 minutes' then used else '{}' end as used,
        failures, coalesce(blocked_until > now(), false) as is_blocked
      from authenticators where account = ${account}::text::uuid for update
    `.maybeOne();
    if (row === undefined) {
      return "none";
    }
    if (row.is_blocked) {
      return "blocked";
    }
    const used = hash.sha256(code).toHex();
    if (!row.used.includes(used) && isRight(row.secret, code)) {
      await tx.sql`
        update authenticators set used = ${[...row.used, used]}, used_at = now(), failures = 0,
          blocked_until = null, is_confirmed = true
        where account = ${account}::text::uuid
      `.exec();
      return "right";
    }
    const failures = row.failures + 1;
    const until = failures < MOST_FAILURES ? null : Timestamp.now().add(BLOCK);
    await tx.sql`
      update authenticators set failures = ${until === null ? failures : 0}, blocked_until = ${until}
      where account = ${account}::text::uuid
    `.exec();
    return "wrong";
  });
}
