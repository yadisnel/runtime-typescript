// `passkey` over the requests of a program: the options of each ceremony, the cookie that waits for its answer, and
// an authenticator of the test that signs with Ed25519.
import {
  passkey,
  type PasskeyClient,
  PasskeyError,
  type Passkeys,
  type PublicKeyCredentialCreationOptionsJSON,
  session,
} from "rt:auth";
import { Bytes } from "rt:bytes";
import { hash, sign } from "rt:crypto";
import { Ctx } from "rt:http";

const COOKIE = "__Host-passkey";
const ID = Bytes.from("the id of a passkey");
const PRESENT_AND_VERIFIED = 0x05;
const PRESENT = 0x01;
const ATTESTED = 0x40;

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

/** A browser that keeps the cookie of the ceremony, and asks for a page of any host. */
class Browser {
  readonly page: string;
  cookie = "";

  constructor(page: string) {
    this.page = page;
  }

  async ask<T>(use: (ctx: Ctx) => Promise<T>): Promise<T> {
    const headers: [string, string][] = this.cookie === "" ? [] : [["cookie", this.cookie]];
    const ctx = Ctx.of(new Request(this.page, { headers }), {});
    try {
      return await use(ctx);
    } finally {
      const [line = ""] = ctx.answered(new Response(null)).getSetCookie();
      const [pair = ""] = line.split(";");
      this.cookie = pair === `${COOKIE}=` ? "" : pair === "" ? this.cookie : pair;
    }
  }
}

function clientData(type: string, challenge: string, origin: string): Bytes {
  return Bytes.from(JSON.stringify({ type, challenge, origin }));
}

class Authenticator {
  readonly #pair = sign.ed25519.generate();
  readonly #site: string;
  readonly #origin: string;
  flags = PRESENT_AND_VERIFIED;
  count = 0;

  constructor(site: string, origin: string) {
    this.#site = site;
    this.#origin = origin;
  }

  #data(flags: number, rest: Bytes): Bytes {
    this.count += 1;
    return Bytes.concat([
      hash.sha256(this.#site),
      Bytes.from(Uint8Array.of(flags, 0, 0, 0, this.count)),
      rest,
    ]);
  }

  register(challenge: string): {
    id: string;
    rawId: string;
    type: string;
    response: { clientDataJSON: string; attestationObject: string };
  } {
    // The key in COSE: OKP, EdDSA, Ed25519 and `x`.
    const key = Bytes.concat([
      Bytes.from(Uint8Array.fromHex("a4010103272006215820")),
      this.#pair.publicKey,
    ]);
    const attested = Bytes.concat([
      Bytes.from(new Uint8Array(16)),
      Bytes.from(Uint8Array.of(0, Number(ID.length))),
      ID,
      key,
    ]);
    const data = this.#data(this.flags | ATTESTED, attested);
    const object = Bytes.concat([
      Bytes.from(Uint8Array.fromHex("a363666d74646e6f6e656761747453746d74a068617574684461746158")),
      Bytes.from(Uint8Array.of(Number(data.length))),
      data,
    ]);
    const id = ID.toBase64(true);
    return {
      id,
      rawId: id,
      type: "public-key",
      response: {
        clientDataJSON: clientData("webauthn.create", challenge, this.#origin).toBase64(true),
        attestationObject: object.toBase64(true),
      },
    };
  }

  signIn(challenge: string): {
    id: string;
    rawId: string;
    type: string;
    response: { clientDataJSON: string; authenticatorData: string; signature: string };
  } {
    const client = clientData("webauthn.get", challenge, this.#origin);
    const data = this.#data(this.flags, Bytes.empty());
    const signature = sign.ed25519.sign(
      this.#pair.secretKey,
      Bytes.concat([data, hash.sha256(client)]),
    );
    const id = ID.toBase64(true);
    return {
      id,
      rawId: id,
      type: "public-key",
      response: {
        clientDataJSON: client.toBase64(true),
        authenticatorData: data.toBase64(true),
        signature: signature.toBase64(true),
      },
    };
  }
}

async function outcome(action: () => Promise<string>): Promise<string> {
  try {
    return await action();
  } catch (error) {
    return error instanceof PasskeyError ? error.code : String(error);
  }
}

const sessions = session<{ userId: string }>({ secret: "a secret" });

const user = { id: Bytes.from("7"), name: "ana@example.org", displayName: "Ana" };

/** The ceremonies of the site at `origin`, whose requests get to the program as `page`. */
async function ceremonies(page: string, origin: string, rpId: string): Promise<void> {
  const site = passkey.server({ origin, rpId, session: sessions });
  const browser = new Browser(page);
  const device = new Authenticator(rpId, origin);
  const creation = await browser.ask((ctx) => site.registrationOptions(ctx, user));
  show("site", `${creation.rp.id} ${creation.rp.name} ${creation.pubKeyCredParams.map(({ alg }) => alg).join(" ")}`);
  show(
    "selection",
    `${creation.authenticatorSelection.residentKey} ${creation.authenticatorSelection.userVerification}`,
  );
  show("the cookie shows the challenge", browser.cookie.includes(creation.challenge));
  const answer = device.register(creation.challenge);
  const credential = await browser.ask((ctx) => site.verifyRegistration(ctx, answer));
  show("credential", `${credential.algorithm} ${credential.id.equals(ID)} ${credential.signCount}`);
  show("the same answer again", await outcome(async () => {
    await browser.ask((ctx) => site.verifyRegistration(ctx, answer));
    return "accepted";
  }));

  const request = await browser.ask((ctx) =>
    site.authenticationOptions(ctx, { allowCredentials: [ID] }));
  show("asks for", request.allowCredentials.map(({ id }) => id === ID.toBase64(true)).join(" "));
  const signed = device.signIn(request.challenge);
  const done = await browser.ask((ctx) => site.verifyAuthentication(ctx, signed, credential));
  show("count", done.newSignCount);
}

async function refusals(): Promise<void> {
  const page = "https://example.org/";
  const site: Passkeys = passkey.server({ origin: "https://example.org", name: "Example", session: sessions });
  const device = new Authenticator("example.org", "https://example.org");
  const browser = new Browser(page);
  const again = await browser.ask((ctx) => site.registrationOptions(ctx, user));
  const credential = await browser.ask((ctx) =>
    site.verifyRegistration(ctx, device.register(again.challenge)));
  const tried = async (from: Browser, challenge: string): Promise<string> =>
    await outcome(
      async () => `count ${(await from.ask((ctx) => site.verifyAuthentication(ctx, device.signIn(challenge), credential))).newSignCount}`,
    );

  const first = await browser.ask((ctx) => site.authenticationOptions(ctx));
  show("without its cookie", await tried(new Browser(page), first.challenge));
  await browser.ask((ctx) => site.authenticationOptions(ctx));
  show("another challenge", await tried(browser, "AAAA"));
  const other = await browser.ask((ctx) => site.registrationOptions(ctx, user));
  show("the cookie of the other ceremony", await tried(browser, other.challenge));
  browser.cookie = `${COOKIE}=changed`;
  show("a changed cookie", await tried(browser, "AAAA"));

  device.flags = PRESENT;
  const strict = await browser.ask((ctx) => site.authenticationOptions(ctx));
  show("without the person", await tried(browser, strict.challenge));
  const lax = await browser.ask((ctx) =>
    site.authenticationOptions(ctx, { userVerification: "preferred" }));
  show("which is only preferred", await tried(browser, lax.challenge));

  const waiting = await browser.ask((ctx) =>
    site.authenticationOptions(ctx, { conditional: true }));
  show("in a field", `${waiting.mediation} ${waiting.timeout} ${waiting.allowCredentials.length}`);
  for (const id of [Bytes.empty(), Bytes.from(new Uint8Array(65))]) {
    show(
      `an id of ${id.length} bytes`,
      await outcome(async () =>
        (await browser.ask((ctx) => site.registrationOptions(ctx, { ...user, id }))).user.id),
    );
  }
  // The server renders the islands that have a client, and only a browser runs its ceremonies.
  const client: PasskeyClient = passkey.client();
  const asked = browser.ask((ctx) => site.registrationOptions(ctx, user));
  const onServer: PublicKeyCredentialCreationOptionsJSON = await asked;
  show(
    "a passkey made on the server",
    await outcome(async () => (await client.register(onServer)).id),
  );
  show("one used there", await outcome(async () => (await client.authenticate(waiting)).id));
}

export async function run(): Promise<string> {
  lines.length = 0;
  await ceremonies("https://example.org/", "https://example.org", "example.org");
  // Behind a proxy that takes the TLS off and gives another host, in the machine of who writes the program, and with
  // the passkeys of all the hosts of a domain.
  await ceremonies("http://10.0.0.7:8443/", "https://example.org:8443", "example.org");
  await ceremonies("http://localhost:3000/", "http://localhost:3000", "localhost");
  await ceremonies("https://evil.example/", "https://shop.example.org", "example.org");
  await refusals();
  return lines.join("\n");
}
