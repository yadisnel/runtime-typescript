// `rt login`: the device authorization of RFC 8628. `rt` asks for a code, a person allows it on the web, and `rt` gets a token.
import { random } from "rt:crypto";
import { i64 } from "rt:num";
import { sql, transaction } from "rt:sql";
import { Duration, Timestamp } from "rt:time";

import { settings } from "../config.ts";
import "./database.ts";
import { forbidden, notFound } from "./problems.ts";
import { type Action, grant, newSecret, secretHash } from "./tokens.ts";

interface Started {
  device_code: string;
  user_code: string;
  verification_uri: string;
  expires_in: i64;
  interval: i32;
}

/** The answers of RFC 8628 (section 3.5) to a code that gives no token, and of RFC 6749. */
type DeviceError =
  | "authorization_pending"
  | "slow_down"
  | "access_denied"
  | "expired_token"
  | "invalid_grant";

/** What a person allows. */
interface Allowed {
  readonly account: string;
  readonly scope: string;
  readonly actions: readonly Action[];
  readonly days: i32;
}

interface CodeRow {
  state: "waiting" | "granted" | "denied";
  account: string | null;
  scope: string | null;
  actions: string[] | null;
  days: i32 | null;
  pause: i32;
  is_early: boolean;
  is_over: boolean;
}

/** The consonants that are not taken for others, so that no code is a word. */
const LETTERS = "BCDFGHJKLMNPQRSTVWXZ";
const LENGTH = 8;
const HALF = 4;
const LIFE = Duration.minutes(15);
const PAUSE = 5;
const TOKEN_LABEL = "rt login";

function userCode(): string {
  let code = "";
  while (code.length < LENGTH) {
    code += LETTERS.charAt(Number(random.int(0, i64(LETTERS.length))));
  }
  return code;
}

/** The code that a person writes, whatever they put between its letters. */
function plainCode(written: string): string {
  return written.toUpperCase().replace(/[^A-Z]/g, "");
}

export async function start(): Promise<Started> {
  const { secret, hash } = newSecret();
  const code = userCode();
  const expires = Timestamp.now().add(LIFE);
  await sql`
    insert into device_codes (hash, user_code, pause, expires_at)
    values (${hash}, ${code}, ${PAUSE}, ${expires})
  `.exec();
  return {
    device_code: secret,
    user_code: `${code.slice(0, HALF)}-${code.slice(HALF)}`,
    verification_uri: new URL("/device", settings().address).href,
    expires_in: i64(LIFE.totalSeconds()),
    interval: PAUSE,
  };
}

/** Whether a code waits for a person. */
export async function isWaiting(written: string): Promise<boolean> {
  const found = await sql<{ hash: string }>`
    select hash from device_codes
    where user_code = ${plainCode(written)} and state = 'waiting' and expires_at > now()
  `.maybeOne();
  return found !== undefined;
}

/** Lets the machine with a code have a token. */
export async function allow(written: string, allowed: Allowed): Promise<void> {
  const { account, scope, actions, days } = allowed;
  await transaction(async (tx) => {
    const member = await tx.sql<{ role: string }>`
      select role from members where scope = ${scope} and account = ${account}::text::uuid
    `.maybeOne();
    if (member === undefined) {
      throw forbidden(`you are not in \`${scope}\``);
    }
    const { rowsAffected } = await tx.sql`
      update device_codes set state = 'granted', account = ${account}::text::uuid, scope = ${scope},
        actions = ${[...actions]}, days = ${days}
      where user_code = ${plainCode(written)} and state = 'waiting' and expires_at > now()
    `.exec();
    if (rowsAffected === 0) {
      throw notFound("that code, or it has ended");
    }
  });
}

/** Refuses a code. */
export async function deny(written: string): Promise<void> {
  await sql`
    update device_codes set state = 'denied'
    where user_code = ${plainCode(written)} and state = 'waiting'
  `.exec();
}

/** The token of a code that a person has allowed. It is given once. */
export async function redeem(code: string): Promise<{ token: string } | { error: DeviceError }> {
  const hash = secretHash(code);
  return await transaction(async (tx) => {
    const row = await tx.sql<CodeRow>`
      select state, account::text as account, scope, actions, days, pause,
        coalesce(asked_at + pause * interval '1 second' > clock_timestamp() + interval '1 second',
          false) as is_early,
        expires_at <= now() as is_over
      from device_codes where hash = ${hash} for update
    `.maybeOne();
    if (row === undefined) {
      return { error: "invalid_grant" };
    }
    if (row.is_over) {
      return { error: "expired_token" };
    }
    const { state, account, scope, days } = row;
    if (state === "granted" && account !== null && scope !== null && days !== null) {
      await tx.sql`delete from device_codes where hash = ${hash}`.exec();
      const actions = (row.actions ?? []).filter((one) => one === "publish" || one === "yank");
      return { token: await grant(tx, { account, scope, actions, days, label: TOKEN_LABEL }) };
    }
    if (state === "denied") {
      return { error: "access_denied" };
    }
    // Each question that comes too early makes the next ones wait more (section 3.5).
    await tx.sql`
      update device_codes set asked_at = clock_timestamp(),
        pause = pause + ${row.is_early ? PAUSE : 0}
      where hash = ${hash}
    `.exec();
    return { error: row.is_early ? "slow_down" : "authorization_pending" };
  });
}
