// @data: vectors crates/rtc-tests/std/auth/jwt.json
// `jwt` (047 T004): the vectors of RFC 7515, tokens that `node:crypto` made with the keys of RFC 7515, RFC 8037 and RFC
// 6979, and the attacks, which are all refused.
import { jwt, type JwtAlgorithm, type JwtKey } from "rt:auth";
import { Bytes } from "rt:bytes";
import { Duration } from "rt:time";
import { validate } from "rt:validate";

import { text } from "./vectors.ts";

interface Pair {
  privatePem: string;
  publicPem: string;
}

interface Vectors {
  secret: string;
  keys: Record<"rsa" | "p256" | "p384" | "ed25519", Pair>;
  made: Record<JwtAlgorithm, string>;
  rfc: Record<"HS256" | "RS256" | "ES256", string>;
}

const { secret: written, keys, made, rfc } = validate<Vectors>(JSON.parse(text));
const secret = Bytes.view(Uint8Array.fromBase64(written, { alphabet: "base64url" }));
const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

function codeOf(error: unknown): string {
  if (!(error instanceof Error)) {
    return "no error";
  }
  return `${error.name} ${"code" in error ? String(error.code) : ""}`;
}

interface Person {
  sub: string;
  name: string;
}

type Options = Parameters<typeof jwt.verify>[2];

async function checked(token: string, by: JwtKey | JwtKey[], options: Options = {}): Promise<string> {
  try {
    const { sub, name } = await jwt.verify<Person>(token, by, options);
    return `${sub} ${name}`;
  } catch (error) {
    return codeOf(error);
  }
}

function encoded(value: string): string {
  return Bytes.from(value).toBase64(true);
}

/** The token with another header and the same signature. */
function reheaded(token: string, header: string): string {
  return encoded(header) + token.slice(token.indexOf("."));
}

const publics: Record<"RS256" | "PS256" | "ES256" | "ES384" | "EdDSA", JwtKey> = {
  RS256: { pem: keys.rsa.publicPem },
  PS256: { pem: keys.rsa.publicPem },
  ES256: { pem: keys.p256.publicPem },
  ES384: { pem: keys.p384.publicPem, kid: "p384" },
  EdDSA: { pem: keys.ed25519.publicPem },
};

async function vectors(): Promise<void> {
  const tolerance = { clockTolerance: Duration.days(36500) };
  for (const [name, key] of [["HS256", secret], ["RS256", publics.RS256], ["ES256", publics.ES256]] as const) {
    show(`rfc ${name} expired`, await jwt.verify<object>(rfc[name], key).then(() => "good", codeOf));
    const { iss, exp } = await jwt.verify<object>(rfc[name], key, tolerance);
    show(`rfc ${name}`, `${iss} ${exp}`);
  }
  for (const name of ["HS256", "HS384", "HS512"] as const) {
    show(name, await checked(made[name], secret));
  }
  const all = Object.values(publics);
  for (const name of ["RS256", "PS256", "ES256", "ES384", "EdDSA"] as const) {
    show(name, `${await checked(made[name], publics[name])}, ${await checked(made[name], all)}`);
    show(`${name} changed`, await checked(`${made[name].slice(0, -8)}AAAAAAAA`, publics[name]));
  }
}

async function signing(): Promise<void> {
  const person: Person = { sub: "7", name: "Ana" };
  const privates: [JwtKey, JwtKey, JwtAlgorithm | undefined][] = [
    ["a text", "a text", undefined],
    [secret, secret, "HS512"],
    [{ pem: keys.rsa.privatePem }, publics.RS256, undefined],
    [{ pem: keys.rsa.privatePem }, publics.PS256, "PS256"],
    [{ pem: keys.p256.privatePem }, publics.ES256, undefined],
    [{ pem: keys.p384.privatePem, kid: "p384" }, publics.ES384, undefined],
    [{ pem: keys.ed25519.privatePem }, publics.EdDSA, undefined],
  ];
  for (const [key, by, algorithm] of privates) {
    const token = await jwt.sign(person, key, algorithm === undefined ? {} : { algorithm });
    show(JSON.stringify(jwt.decode(token).header), await checked(token, by));
  }
  const token = await jwt.sign({ sub: "1", iat: 1000 }, "k", {
    expiresIn: Duration.minutes(5),
    issuer: "me",
    audience: ["a", "b"],
    subject: "7",
    kid: "k1",
  });
  const { header, payload } = jwt.decode(token);
  show("options", `${JSON.stringify(header)} ${JSON.stringify(payload)}`);
  const mismatched = jwt.sign(person, { pem: keys.p256.privatePem }, { algorithm: "RS256" });
  show("another algorithm", await mismatched.then(() => "good", codeOf));
  show("PEM as a secret", await jwt.sign(person, keys.rsa.publicPem).then(() => "good", codeOf));
}

async function attacks(): Promise<void> {
  const token = made.RS256;
  const by = publics.RS256;
  for (const alg of ["none", "None", "", "HS256", "RS512", "ES256"]) {
    const changed = reheaded(token, `{"alg":"${alg}"}`);
    show(`alg ${alg}`, `${await checked(changed, by)}, ${await checked(`${changed.slice(0, changed.lastIndexOf("."))}.`, by)}`);
  }
  const signed = await jwt.sign({ sub: "7", name: "Eve" }, secret);
  show("public key as a secret", await checked(signed, keys.rsa.publicPem));
  show("crit", await checked(reheaded(token, '{"alg":"RS256","crit":["exp"],"exp":1}'), by));
  show("not accepted", await checked(token, by, { algorithms: ["PS256", "ES256"] }));
  show("accepted", await checked(token, by, { algorithms: ["RS256"] }));
  show("another kid", await checked(made.ES384, { pem: keys.p384.publicPem, kid: "old" }));
  show("no keys", await checked(token, []));
  show("DER signature", await checked(`${made.ES256}AA`, publics.ES256));
  for (const bad of ["", "a.b", "a.b.c.d", `${token}=`, `${token}.`, `${encoded("[]")}.${encoded("{}")}.`, ` ${token}`]) {
    show(`malformed ${bad.length}`, await checked(bad, by));
  }
}

/** What a token has besides the person, right or wrong. */
interface Extra {
  exp?: number | string;
  nbf?: number;
  aud?: string[] | number[];
  iss?: string;
  name?: number;
}

async function claims(): Promise<void> {
  const now = Math.floor(Date.now() / 1000);
  const of = (extra: Extra) => jwt.sign({ sub: "7", name: "Ana", ...extra }, "k");
  const cases: [string, Extra, Options][] = [
    ["expired", { exp: now - 5 }, {}],
    ["expired in the tolerance", { exp: now - 5 }, { clockTolerance: Duration.minutes(1) }],
    ["not yet", { nbf: now + 100 }, {}],
    ["not yet in the tolerance", { nbf: now + 100 }, { clockTolerance: Duration.minutes(2) }],
    ["exp of text", { exp: "2099" }, {}],
    ["no audience", {}, { audience: "me" }],
    ["another audience", { aud: ["you"] }, { audience: "me" }],
    ["one audience", { aud: ["you", "me"] }, { audience: "me" }],
    ["audience of numbers", { aud: [1] }, {}],
    ["another issuer", { iss: "you" }, { issuer: "me" }],
    ["the issuer", { iss: "me" }, { issuer: "me" }],
    ["claims of another type", { name: 7 }, {}],
  ];
  for (const [name, extra, options] of cases) {
    show(name, await checked(await of(extra), "k", options));
  }
}

export async function run(): Promise<string> {
  await vectors();
  await signing();
  await attacks();
  await claims();
  return lines.join("\n");
}
