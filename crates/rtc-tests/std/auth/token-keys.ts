// @data: vectors crates/rtc-tests/std/auth/jwt.json
// `jwt`: the older forms of its keys, those that it refuses, what goes in a token by itself and which check comes first.
import { jwt, type JwtKey } from "rt:auth";
import { Bytes } from "rt:bytes";
import { Duration } from "rt:time";
import { validate } from "rt:validate";

import { text } from "./vectors.ts";

interface Vectors {
  keys: Record<"rsa" | "p256" | "p384", { publicPem: string }>;
  older: Record<"rsa" | "p256" | "p384", string>;
  p521: string;
}

interface Person {
  sub: string;
}

const { keys, older, p521 } = validate<Vectors>(JSON.parse(text));
const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

async function tried(action: () => Promise<string>): Promise<string> {
  try {
    return await action();
  } catch (error) {
    return error instanceof Error && "code" in error ? String(error.code) : "another error";
  }
}

async function forms(): Promise<void> {
  for (const name of ["rsa", "p256", "p384"] as const) {
    const pem = older[name];
    const token = await jwt.sign({ sub: "7" }, { pem });
    const { sub } = await jwt.verify<Person>(token, { pem: keys[name].publicPem });
    show(`${pem.split("\n")[0]}`, `${sub} ${JSON.stringify(jwt.decode(token).header)}`);
  }
}

async function refused(): Promise<void> {
  const token = await jwt.sign({ sub: "7" }, "k");
  const wrong: [string, JwtKey][] = [
    ["an empty text", ""],
    ["no bytes", Bytes.empty()],
    ["bytes of a PEM", Bytes.from(keys.rsa.publicPem)],
    ["P-521", { pem: p521 }],
    ["no PEM", { pem: "a key" }],
    ["a public key", { pem: keys.p256.publicPem }],
  ];
  for (const [name, key] of wrong) {
    const signed = await tried(() => jwt.sign({ sub: "7" }, key));
    const verified = await tried(async () => (await jwt.verify<Person>(token, key)).sub);
    show(name, `${signed.startsWith("ERR_") ? signed : "signed"}, ${verified}`);
  }
}

async function written(): Promise<void> {
  const before = Math.floor(Date.now() / 1000);
  const { iat = 0, exp } = await jwt.verify<Person>(await jwt.sign({ sub: "7" }, "k"), "k");
  show("iat is now", iat >= before && iat <= Date.now() / 1000);
  show("exp", exp);
  const key = { pem: older.p256, kid: "of the key" };
  const own = await jwt.sign({ sub: "7", iss: "claims" }, key);
  const given = await jwt.sign(
    { sub: "7", iss: "claims" },
    key,
    { kid: "of the options", issuer: "options" },
  );
  for (const token of [own, given]) {
    const { header, payload } = jwt.decode(token);
    show(JSON.stringify(header), "iss" in payload ? payload.iss : "none");
  }
}

async function order(): Promise<void> {
  const past = Math.floor(Date.now() / 1000) - 100;
  const verified = (claims: object, key: string, options: Parameters<typeof jwt.verify>[2] = {}) =>
    tried(async () => (await jwt.verify<Person>(await jwt.sign(claims, "k"), key, options)).sub);
  show("expired and of another key", await verified({ sub: "7", exp: past }, "other"));
  show(
    "expired and of another audience",
    await verified({ sub: "7", exp: past }, "k", { audience: "me" }),
  );
  show(
    "a second out of the tolerance",
    await verified({ sub: "7", exp: past }, "k", { clockTolerance: Duration.seconds(99) }),
  );
  show("nbf of text", await verified({ sub: "7", nbf: "now" }, "k"));
  show("iat of text", await verified({ sub: "7", iat: "now" }, "k"));
  show("aud of a number", await verified({ sub: "7", aud: 7 }, "k"));
  show("no issuer", await verified({ sub: "7" }, "k", { issuer: "me" }));
  const token = await jwt.sign({ sub: "7" }, "k");
  show(
    "exp asked for",
    await tried(async () => `${(await jwt.verify<{ exp: number }>(token, "k")).exp}`),
  );
}

export async function run(): Promise<string> {
  await forms();
  await refused();
  await written();
  await order();
  return lines.join("\n");
}
