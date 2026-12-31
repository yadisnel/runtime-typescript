// @data: vectors crates/rtc-tests/std/auth/jwt.json
// @std: auth/jwk_set
// @std: auth/jwks
// The sets of keys of an issuer: the keys that they give, the ones that are left out, and when a set is
// brought again. The clock and the requests are of the test.
import { jwt, type JwtAlgorithm } from "rt:auth";
import { validate } from "rt:validate";

import { keysOf } from "rt:auth/jwk_set";
import { JwksError, KeyCache } from "rt:auth/jwks";
import { text } from "./vectors.ts";

interface Vectors {
  made: Record<JwtAlgorithm, string>;
  set: unknown;
}

const vectors = validate<Vectors>(JSON.parse(text));
const setText = JSON.stringify(vectors.set);
const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

const TTL = 3_600_000;
const EC = '"kty":"EC","crv":"P-256"';

function parsed(): void {
  show("keys", keysOf(setText)?.length === 4);
  show("not JSON", keysOf("<html>"));
  show("no set", keysOf('{"key":1}'));
  show("an empty set", keysOf('{"keys":[]}')?.length);
  const left = [
    `{${EC},"x":"AA","y":"AA"}`,
    '{"kty":"oct","k":"AA"}',
    '{"kty":"EC","crv":"secp256k1","x":"AA","y":"AA"}',
    '{"kty":"RSA","n":"","e":"AQAB"}',
    // 1024 bits, which are too few to sign.
    `{"kty":"RSA","n":"${"_".repeat(170)}8","e":"AQAB"}`,
    "7",
  ];
  show("left out", keysOf(`{"keys":[${left.join(",")}]}`)?.length);
}

async function verified(): Promise<void> {
  const cache = new KeyCache("https://id.example/keys", TTL, async () => setText);
  for (const algorithm of ["RS256", "PS256", "ES256", "ES384", "EdDSA"] as const) {
    const claims = await jwt.verify(vectors.made[algorithm], cache, { algorithms: [algorithm] })
      .then(() => "good", (error) => error instanceof Error ? error.message : "other");
    show(algorithm, claims);
  }
}

/** An issuer whose clock and whose answers the test sets. */
class Issuer {
  now = 1_000_000;
  asked = 0;
  answer: string | null = setText;

  readonly cache = new KeyCache(
    "https://id.example/keys",
    TTL,
    async () => {
      this.asked += 1;
      if (this.answer === null) {
        throw new Error("down");
      }
      return this.answer;
    },
    () => this.now,
  );

  async find(kid?: string): Promise<string> {
    try {
      const keys = await this.cache.find(kid);
      return `${keys.length > 0 ? "keys" : "none"} ${this.asked}`;
    } catch (error) {
      return `${error instanceof JwksError ? error.code : "other"} ${this.asked}`;
    }
  }
}

async function kept(): Promise<void> {
  const issuer = new Issuer();
  show("two at once", (await Promise.all([issuer.find(), issuer.find()])).join(", "));
  show("kept", await issuer.find());
  show("unknown at once", await issuer.find("new"));
  issuer.now += 30_000;
  show("unknown later", await issuer.find("new"));
  show("unknown again", await issuer.find("newer"));
  issuer.now += TTL;
  show("old", await issuer.find());
  issuer.answer = null;
  issuer.now += TTL;
  show("down", await issuer.find());
  show("down, at once", await issuer.find());
  issuer.now += 30_000;
  show("down, later", await issuer.find());
  issuer.now += TTL;
  show("down for long", await issuer.find());
  issuer.answer = "<html>";
  issuer.now += 30_000;
  show("no set", await issuer.find());
  issuer.answer = setText;
  issuer.now += 30_000;
  show("back", await issuer.find());
  const never = new Issuer();
  never.answer = null;
  show("never", await never.find());
}

export async function run(): Promise<string> {
  parsed();
  await verified();
  await kept();
  return lines.join("\n");
}
