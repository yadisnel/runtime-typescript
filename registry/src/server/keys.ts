// The key that signs, and those that signed before (061 FR-010). The registry signs with the key of its settings. The table
// has the public ones, with the dates between which each one signs.
import { sign } from "rt:crypto";
import { base64 } from "rt:encoding";
import { sql, type Transaction, transaction } from "rt:sql";
import { Duration, Timestamp } from "rt:time";

import { settings } from "../config.ts";
import { instant, type Signer, signerId } from "../lib/seal.ts";
import "./database.ts";

interface PublicKey {
  /** Its 32 bytes in base64. */
  key: string;
  from: string;
  until?: string | undefined;
}

interface KeyRow {
  public_key: string;
  valid_from: Timestamp;
  /** Its end, written as the API writes it. */
  until: string | null;
}

const KEY_LENGTH = 32;
const PROBE = "rt-registry";
/** How long the replicas that still have the key before may sign with it, after the first one that has the new key. */
const OVERLAP = Duration.hours(1);

let signer: Signer | undefined;

/** The key of the settings: its 32 secret bytes and then the 32 public ones. */
export function currentSigner(): Signer {
  if (signer === undefined) {
    const pair = base64.decode(settings().signingKey);
    const [secretKey, publicKey] = [pair.slice(0, KEY_LENGTH), pair.slice(KEY_LENGTH)];
    if (pair.length !== 2 * KEY_LENGTH) {
      throw new Error("APP_SIGNING_KEY is not the base64 of 64 bytes");
    }
    if (!sign.ed25519.verify(publicKey, PROBE, sign.ed25519.sign(secretKey, PROBE))) {
      throw new Error("the two halves of APP_SIGNING_KEY are not of the same key");
    }
    signer = { id: signerId(publicKey), publicKey, secretKey };
  }
  return signer;
}

/** Puts the key of the settings among those of the registry, and gives an end to the one before when it is another. */
export async function enrol(now: Timestamp = Timestamp.now()): Promise<void> {
  const { id, publicKey } = currentSigner();
  const from = Timestamp.fromEpochSeconds(now.epochSeconds);
  await transaction(async (tx) => {
    // Only one replica at a time, or two new keys could be without an end.
    await tx.sql`lock table signing_keys in share row exclusive mode`.exec();
    const { rowsAffected } = await tx.sql`
      insert into signing_keys (id, public_key, valid_from)
      values (${id}, ${base64.encode(publicKey)}, ${from})
      on conflict (id) do nothing
    `.exec();
    if (rowsAffected > 0) {
      await tx.sql`
        update signing_keys set valid_until = ${from.add(OVERLAP)}
        where id <> ${id} and valid_until is null
      `.exec();
    }
  });
}

/** Whether the key of the settings may sign something of this moment. The lock keeps its dates as they are until the end. */
export async function maySign(tx: Transaction, at: Timestamp): Promise<boolean> {
  const found = await tx.sql<{ id: string }>`
    select id from signing_keys
    where id = ${currentSigner().id} and valid_from <= ${at}
      and (valid_until is null or valid_until >= ${at})
    for share
  `.maybeOne();
  return found !== undefined;
}

/** All the public keys: what an old one signed is still good. */
export async function publicKeys(): Promise<PublicKey[]> {
  const rows = await sql<KeyRow>`
    select public_key, valid_from,
      to_char(valid_until at time zone 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') as until
    from signing_keys order by valid_from desc, id
  `;
  return rows.map(({ public_key, valid_from, until }) => ({
    key: public_key,
    from: instant(valid_from),
    until: until ?? undefined,
  }));
}
