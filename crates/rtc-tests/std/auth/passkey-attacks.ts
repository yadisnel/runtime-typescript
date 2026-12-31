// What somebody tries with the answers of the passkeys of another: to send one again, late, from another session or
// browser, for another ceremony, or to a replica that did not ask. The authenticator does not count its signatures,
// so nothing but its question says that an answer is an old one.
import {
  type CookieJar,
  passkey,
  PasskeyError,
  type Passkeys,
  type RecordServer,
  type RecordStore,
  session,
  type SessionContext,
  type StoredCredential,
} from "rt:auth";
import { Bytes } from "rt:bytes";
import { hash, sign } from "rt:crypto";
import { remove, tempDir } from "rt:fs";
import { sqlite } from "rt:sqlite";
import { Duration } from "rt:time";

const ORIGIN = "https://example.org";
const COOKIE = "__Host-passkey";
const ID = Bytes.from("the id of a passkey");
const PRESENT_AND_VERIFIED = 0x05;
/** The start of an Ed25519 key in DER, up to its 32 bytes (RFC 8410). */
const KEY_START = Bytes.from(Uint8Array.fromHex("302a300506032b6570032100"));

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

class Jar implements CookieJar {
  readonly values = new Map<string, string>();

  get(name: string): string | undefined {
    return this.values.get(name);
  }

  set(name: string, value: string): void {
    this.values.set(name, value);
  }

  delete(name: string): void {
    this.values.delete(name);
  }
}

class Browser implements SessionContext {
  readonly cookies = new Jar();

  /** Another browser with the cookies that this one has now, as who takes them. */
  copy(): Browser {
    const other = new Browser();
    for (const [name, value] of this.cookies.values) {
      other.cookies.set(name, value);
    }
    return other;
  }
}

class Memory implements RecordServer, RecordStore {
  readonly records = new Map<string, string>();
  minutes = 0;

  records$(_use: string): RecordStore {
    return this;
  }

  async load(name: string): Promise<string | null> {
    return this.records.get(name) ?? null;
  }

  async save(name: string, record: string, ttl: Duration): Promise<void> {
    this.minutes = ttl.totalSeconds() / 60;
    this.records.set(name, record);
  }

  async renew(name: string, record: string, _ttl: Duration): Promise<boolean> {
    if (!this.records.has(name)) {
      return false;
    }
    this.records.set(name, record);
    return true;
  }

  async remove(name: string): Promise<void> {
    this.records.delete(name);
  }

  async take(name: string): Promise<string | null> {
    const record = this.records.get(name) ?? null;
    this.records.delete(name);
    return record;
  }

  /** Makes the questions as if their time had gone by, in a store that takes nothing out. */
  age(): void {
    for (const [name, record] of [...this.records]) {
      this.records.set(name, record.replace(/"until":[0-9]+/, `"until":${Date.now()}`));
    }
  }
}

const pair = sign.ed25519.generate();
const key = Bytes.concat([KEY_START, pair.publicKey]).toBase64();

const credential: StoredCredential = {
  id: ID,
  algorithm: "EdDSA",
  publicKey: `-----BEGIN PUBLIC KEY-----\n${key}\n-----END PUBLIC KEY-----\n`,
  signCount: 0,
  aaguid: "",
  transports: [],
  isBackupEligible: false,
  isBackedUp: false,
};

/** The answer of the passkey to `challenge`, in a page of `origin`. */
function answerTo(challenge: string, origin: string = ORIGIN): {
  id: string;
  rawId: string;
  type: string;
  response: { clientDataJSON: string; authenticatorData: string; signature: string };
} {
  const client = Bytes.from(JSON.stringify({ type: "webauthn.get", challenge, origin }));
  const data = Bytes.concat([
    hash.sha256(new URL(origin).hostname),
    Bytes.from(Uint8Array.of(PRESENT_AND_VERIFIED, 0, 0, 0, 0)),
  ]);
  const signature = sign.ed25519.sign(pair.secretKey, Bytes.concat([data, hash.sha256(client)]));
  return {
    id: ID.toBase64(true),
    rawId: ID.toBase64(true),
    type: "public-key",
    response: {
      clientDataJSON: client.toBase64(true),
      authenticatorData: data.toBase64(true),
      signature: signature.toBase64(true),
    },
  };
}

async function asked(site: Passkeys, browser: Browser): Promise<string> {
  return (await site.authenticationOptions(browser)).challenge;
}

/** What `site` says of the right answer to `challenge` in `browser`. */
async function tried(
  site: Passkeys,
  browser: Browser,
  challenge: string,
  origin: string = ORIGIN,
): Promise<string> {
  try {
    await site.verifyAuthentication(browser, answerTo(challenge, origin), credential);
    return "signed in";
  } catch (error) {
    return error instanceof PasskeyError ? error.code : String(error);
  }
}

const sessions = session<{ userId: string }>({ secret: "a secret" });

async function signedIn(browser: Browser): Promise<void> {
  await sessions.write(browser, { userId: "7" });
  await sessions.regenerate(browser);
}

async function answers(): Promise<void> {
  const site = passkey.server({ origin: ORIGIN, session: sessions });
  const browser = new Browser();
  const challenge = await asked(site, browser);
  const thief = browser.copy();
  show("the first answer", await tried(site, browser, challenge));
  show("the same one", await tried(site, browser, challenge));
  show("with the cookies of before", await tried(site, thief, challenge));

  const next = await asked(site, browser);
  const copies = [browser.copy(), browser.copy(), browser.copy()];
  const all = await Promise.all(copies.map((copy) => tried(site, copy, next)));
  show("three at once", all.filter((one) => one === "signed in").length);

  const right = await asked(site, browser);
  const before = browser.copy();
  show("a wrong one", await tried(site, browser, "AAAA"));
  show("the right one after it", await tried(site, before, right));

  const unknown = await asked(site, browser);
  const kept = browser.copy();
  const nobodys = site.verifyAuthentication(browser, answerTo(unknown), undefined);
  show("of a passkey that nobody has", await nobodys.then(() => "signed in", (error: unknown) => error instanceof PasskeyError ? error.code : String(error)));
  show("the right one after that", await tried(site, kept, unknown));

  const first = await asked(site, browser);
  const early = browser.copy();
  const second = await asked(site, browser);
  show("to the last question", await tried(site, browser, second));
  show("to the one before, without a session", await tried(site, early, first));
}

async function inSessions(): Promise<void> {
  const site = passkey.server({ origin: ORIGIN, session: sessions });
  const browser = new Browser();
  const nobody = await asked(site, browser);
  await signedIn(browser);
  show("asked before the sign-in", await tried(site, browser, nobody));
  show("in its session", await tried(site, browser, await asked(site, browser)));

  const old = await asked(site, browser);
  await sessions.write(browser, { userId: "8" });
  show("after a change of the session", await tried(site, browser, old));
  const changed = await asked(site, browser);
  await sessions.regenerate(browser);
  show("after another id of the session", await tried(site, browser, changed));
  const ended = await asked(site, browser);
  await sessions.destroy(browser);
  show("after the end of the session", await tried(site, browser, ended));

  await signedIn(browser);
  const mine = await asked(site, browser);
  const other = new Browser();
  await signedIn(other);
  other.cookies.set(COOKIE, browser.cookies.get(COOKIE) ?? "");
  show("in another session of the person", await tried(site, other, mine));
  const alone = browser.copy();
  alone.cookies.delete(COOKIE);
  show("without the cookie of the question", await tried(site, alone, mine));
  show("which waits for its browser", await tried(site, browser, mine));

  const first = await asked(site, browser);
  const early = browser.copy();
  const second = await asked(site, browser);
  show("to the question before the last", await tried(site, early, first));
  show("which spends the last one too", await tried(site, browser, second));
}

async function ceremonies(): Promise<void> {
  const store = new Memory();
  const site = passkey.server({ origin: ORIGIN, session: sessions, store });
  const browser = new Browser();
  const user = { id: Bytes.from("7"), name: "ana", displayName: "Ana" };
  const { challenge } = await site.registrationOptions(browser, user);
  show("to the question of a new passkey", await tried(site, browser, challenge));

  const late = await asked(site, browser);
  show("minutes", store.minutes);
  const [name = "", record = ""] = [...store.records].at(-1) ?? [];
  const value = browser.cookies.get(COOKIE)?.split(".").at(-1) ?? "-";
  show("the store has the value of the cookie", `${name} ${record}`.includes(value));
  show("the cookie has the challenge", browser.cookies.get(COOKIE)?.includes(late));
  store.age();
  show("after its time", await tried(site, browser, late));

  await signedIn(browser);
  store.records.clear();
  await Promise.all(Array.from({ length: 20 }, () => asked(site, browser)));
  show("questions of a session that asks twenty times", store.records.size);

  const evil = "https://evil.example";
  show("in a page of another site", await tried(site, browser, await asked(site, browser), evil));
  const near = "https://login.example.org";
  show("in another host", await tried(site, browser, await asked(site, browser), near));
  const plain = "http://example.org";
  show("in a page without TLS", await tried(site, browser, await asked(site, browser), plain));
}

async function replicas(): Promise<void> {
  const site = passkey.server({ origin: ORIGIN, session: sessions });
  const browser = new Browser();
  const challenge = await asked(site, browser);
  const [, value = ""] = (browser.cookies.get(COOKIE) ?? "").split(".");
  browser.cookies.set(COOKIE, `another-process.${value}`);
  show("in a process that did not ask", await tried(site, browser, challenge));
  for (const cookie of ["", ".", "changed", value]) {
    browser.cookies.set(COOKIE, cookie);
    show(`the cookie ${cookie === value ? "without its process" : JSON.stringify(cookie)}`, await tried(site, browser, challenge));
  }

  const folder = await tempDir();
  const store = sqlite.open(`${folder.path}/data.db`);
  const one = passkey.server({ origin: ORIGIN, session: sessions, store });
  const two = passkey.server({ origin: ORIGIN, session: sessions, store });
  const shared = await asked(one, browser);
  const copy = browser.copy();
  const both = await Promise.all([tried(one, browser, shared), tried(two, copy, shared)]);
  show("two replicas with one store at once", both.filter((each) => each === "signed in").length);
  show("a replica that did not ask", await tried(two, browser, await asked(one, browser)));
  await store.close();
  await remove(folder.path, { recursive: true });
}

function made(origin: string, rpId?: string): string {
  try {
    passkey.server(rpId === undefined ? { origin, session: sessions } : { origin, rpId, session: sessions });
    return "good";
  } catch (error) {
    return error instanceof PasskeyError ? `${error.code} ${error.message}` : String(error);
  }
}

function origins(): void {
  const all = [
    "https://example.org",
    "https://example.org:8443/",
    "http://localhost:3000",
    "http://shop.localhost",
    "",
    "example.org",
    "http://example.org",
    "https://example.org/shop",
    "https://example.org/?a",
    "https://ana@example.org",
    "https://192.0.2.7",
    "https://[2001:db8::7]",
    "ftp://example.org",
  ];
  for (const origin of all) {
    show(`origin ${JSON.stringify(origin)}`, made(origin));
  }
  for (const rpId of ["example.org", "shop.example.org", "", "org", "ample.org", ".example.org", "evil.example"]) {
    show(`rpId ${JSON.stringify(rpId)}`, made("https://shop.example.org", rpId));
  }
}

export async function run(): Promise<string> {
  lines.length = 0;
  await answers();
  await inSessions();
  await ceremonies();
  await replicas();
  origins();
  return lines.join("\n");
}
