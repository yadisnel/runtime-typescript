// The codes of an authenticator app (RFC 6238).
import { totp } from "rt:auth";
import { Bytes } from "rt:bytes";
import { aead, CryptoError, hash, kdf, random } from "rt:crypto";
import { sql, transaction } from "rt:sql";
import { Duration, Timestamp } from "rt:time";

import { settings } from "../config.ts";
import "./database.ts";
import { conflict } from "./problems.ts";

/** What a code is; `added` for the first right one of an app. */
type Verdict = "added" | "right" | "wrong" | "blocked" | "none";

interface AuthenticatorRow {
  secret: string;
  is_confirmed: boolean;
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

/** The address that the app of an account reads. It is the same each time until a right code confirms it, and then it is
 * not shown again. */
export async function begin(account: string, name: string): Promise<string> {
  await sql`
    insert into authenticators (account, secret)
    values (${account}::text::uuid, ${aead.seal(key(), random.bytes(SECRET_LENGTH))})
    on conflict (account) do nothing
  `.exec();
  const { secret } = await sql<{ secret: string }>`
    select case when is_confirmed then '' else secret end as secret
    from authenticators where account = ${account}::text::uuid
  `.one();
  if (secret === "") {
    throw conflict("the account has a second factor");
  }
  return totp.uri(opened(secret), name, ISSUER);
}

/** Whether an account has an app whose codes work. */
export async function isConfirmed(account: string): Promise<boolean> {
  const row = await sql<{ is_confirmed: boolean }>`
    select is_confirmed from authenticators where account = ${account}::text::uuid
  `.maybeOne();
  return row?.is_confirmed ?? false;
}

function opened(sealed: string): Bytes {
  try {
    return aead.open(key(), sealed);
  } catch (error) {
    if (error instanceof CryptoError) {
      throw new Error("a second factor was sealed with another APP_SECRET", { cause: error });
    }
    throw error;
  }
}

/** Checks a code, which is good once, whatever the person writes between its digits. The first right one confirms the
 * second factor when `mayAdd`, which is for who has just signed in, unless the account has a passkey by then: somebody
 * else may have seen the key. */
export async function check(account: string, written: string, mayAdd = false): Promise<Verdict> {
  const code = written.replace(/\D/g, "");
  return await transaction<Verdict>(async (tx) => {
    const row = await tx.sql<AuthenticatorRow>`
      select secret, is_confirmed, case when used_at > now() - interval '2 minutes' then used else '{}' end as used,
        failures, coalesce(blocked_until > now(), false) as is_blocked
      from authenticators
      where account = ${account}::text::uuid
        and (is_confirmed or ${mayAdd}
          and not exists (select 1 from passkeys where account = ${account}::text::uuid))
      for update
    `.maybeOne();
    if (row === undefined) {
      return "none";
    }
    if (row.is_blocked) {
      return "blocked";
    }
    const used = hash.sha256(code).toHex();
    if (!row.used.includes(used) && totp.verify(opened(row.secret), code)) {
      await tx.sql`
        update authenticators set used = ${[...row.used, used]}, used_at = now(), failures = 0,
          blocked_until = null, is_confirmed = true
        where account = ${account}::text::uuid
      `.exec();
      return row.is_confirmed ? "right" : "added";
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
