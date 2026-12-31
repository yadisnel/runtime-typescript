// `oauth`: sign-ins with a provider that this program plays, which checks PKCE as the real ones do, and the
// answers that a client refuses. The endpoints of the four named providers are those that they publish.
import {
  type CookieJar,
  type IdTokenClaims,
  jwt,
  JwtError,
  OAuthClient,
  type OAuthContext,
  OAuthError,
  type ProviderAnswer,
  type ProviderRequest,
} from "rt:auth";
import type { Bytes } from "rt:bytes";
import { hash, keys } from "rt:crypto";
import { Duration } from "rt:time";

const ISSUER = "https://id.example";
const REDIRECT = "https://app.example/return";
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

class Page implements OAuthContext {
  readonly cookies: Jar;
  url = new URL(REDIRECT);

  constructor(cookies: Jar = new Jar()) {
    this.cookies = cookies;
  }
}

const pair = keys.generateEcdsa("p256");
const other = keys.generateEcdsa("p256");

/** The coordinates of a public key: the last 64 bytes of its DER. */
function pointOf(pem: string): Bytes {
  const [block] = keys.parsePem(pem);
  if (block === undefined) {
    throw new Error("no key");
  }
  return block.der.slice(block.der.length - 64);
}

/** What the provider does wrong. */
type Fault = "none" | "issuer" | "audience" | "nonce" | "party" | "key" | "expired" | "nobody" | "no token" | "refused" | "html" | "document" | "endpoint" | "script" | "clear";

/** The provider: it keeps what the browser brought, and answers what the client asks. */
class Provider {
  fault: Fault = "none";
  readonly requests: string[] = [];
  #nonce = "";
  #challenge = "";

  /** What the person does at the page of the provider: the address where the browser goes back. */
  allow(location: string): URL {
    const query = new URL(location).searchParams;
    this.#nonce = query.get("nonce") ?? "";
    this.#challenge = query.get("code_challenge") ?? "";
    const back = new URL(query.get("redirect_uri") ?? "");
    back.searchParams.set("code", "a code");
    back.searchParams.set("state", query.get("state") ?? "");
    back.searchParams.set("iss", ISSUER);
    return back;
  }

  async send(request: ProviderRequest): Promise<ProviderAnswer> {
    const { pathname } = new URL(request.url);
    this.requests.push(`${request.body === undefined ? "GET" : "POST"} ${pathname}`);
    switch (pathname) {
      case "/.well-known/openid-configuration":
        return { status: 200, text: this.#document() };
      case "/keys":
        return { status: 200, text: this.#keys() };
      default:
        return await this.#token(new URLSearchParams(request.body ?? ""));
    }
  }

  #document(): string {
    return JSON.stringify({
      issuer: this.fault === "document" ? "https://evil.example" : ISSUER,
      authorization_endpoint: this.fault === "script" ? "javascript://localhost/%0aalert(1)" : `${ISSUER}/authorize?tenant=1`,
      token_endpoint: this.fault === "endpoint" ? "/token" : this.fault === "clear" ? "http://id.example/token" : `${ISSUER}/token`,
      jwks_uri: `${ISSUER}/keys`,
      token_endpoint_auth_methods_supported: ["client_secret_post"],
      authorization_response_iss_parameter_supported: true,
    });
  }

  #keys(): string {
    const point = pointOf(pair.publicKeyPem);
    const [x, y] = [point.slice(0, 32).toBase64(true), point.slice(32).toBase64(true)];
    return JSON.stringify({ keys: [{ kty: "EC", crv: "P-256", kid: "k1", use: "sig", x, y }] });
  }

  async #token(form: URLSearchParams): Promise<ProviderAnswer> {
    if (form.get("grant_type") === "refresh_token") {
      return { status: 200, text: JSON.stringify({ access_token: "a2", token_type: "bearer" }) };
    }
    const isProved = hash.sha256(form.get("code_verifier") ?? "").toBase64(true) === this.#challenge;
    const isClient = form.get("client_id") === "me" && form.get("client_secret") === "a secret";
    if (!isProved || !isClient || this.fault === "refused") {
      return { status: 400, text: JSON.stringify({ error: "invalid_grant" }) };
    }
    if (this.fault === "html") {
      return { status: 502, text: "<h1>Bad gateway</h1>" };
    }
    const answer = { access_token: "a1", token_type: "Bearer", expires_in: 3600, refresh_token: "r1" };
    if (this.fault === "no token") {
      return { status: 200, text: JSON.stringify(answer) };
    }
    return { status: 200, text: JSON.stringify({ ...answer, id_token: await this.#idToken() }) };
  }

  #idToken(): Promise<string> {
    const claims = {
      nonce: this.fault === "nonce" ? "another" : this.#nonce,
      email: "ana@example.com",
      azp: this.fault === "party" ? "another client" : "me",
    };
    const pem = this.fault === "key" ? other.privateKeyPem : pair.privateKeyPem;
    return jwt.sign(claims, { pem, kid: "k1" }, {
      issuer: this.fault === "issuer" ? "https://evil.example" : ISSUER,
      audience: this.fault === "audience" ? "another client" : "me",
      subject: this.fault === "nobody" ? "" : "7",
      expiresIn: this.fault === "expired" ? Duration.minutes(-5) : Duration.minutes(5),
    });
  }
}

function clientOf(provider: Provider, name: "google" | "github" | "microsoft" | "apple" | null = null): OAuthClient {
  const options = { clientId: "me", clientSecret: "a secret", redirectUri: REDIRECT };
  return new OAuthClient({ ...options, provider: name ?? { issuer: ISSUER } }, (request) => provider.send(request));
}

function codeOf(error: unknown): string {
  if (error instanceof OAuthError) {
    return `${error.code} ${error.reason ?? "-"}`;
  }
  return error instanceof JwtError ? error.code : "other";
}

/** The person that signs in. `turn` changes the address or the cookies on the way back. */
async function signedIn(provider: Provider, turn: (back: URL, page: Page) => void = () => {}): Promise<string> {
  const client = clientOf(provider);
  const page = new Page();
  try {
    const response = await client.authorize(page);
    page.url = provider.allow(response.headers.get("location") ?? "");
    turn(page.url, page);
    const { tokens, idToken } = await client.callback(page);
    const claims: IdTokenClaims | undefined = idToken;
    return `${claims?.sub} ${claims?.email} ${tokens.accessToken} ${tokens.refreshToken} ${tokens.expiresIn?.totalSeconds()}`;
  } catch (error) {
    return codeOf(error);
  }
}

async function good(): Promise<void> {
  const provider = new Provider();
  show("signed in", await signedIn(provider));
  show("requests", provider.requests.join(", "));
  const client = clientOf(provider);
  const page = new Page();
  const response = await client.authorize(page, { prompt: "login", loginHint: "ana" });
  const location = new URL(response.headers.get("location") ?? "");
  show("status", response.status);
  const shown = ["tenant", "response_type", "client_id", "redirect_uri", "scope", "code_challenge_method", "prompt", "login_hint"];
  show("query", shown.map((name) => location.searchParams.get(name)).join("|"));
  page.url = provider.allow(location.href);
  const sealed = page.cookies.get("__Host-oauth") ?? "";
  await client.callback(page);
  show("cookie", page.cookies.get("__Host-oauth"));
  show("twice", await client.callback(page).then(() => "good", codeOf));
  show("state in the cookie", sealed.includes(location.searchParams.get("state") ?? "-"));
  show("refreshed", (await client.refresh("r1")).accessToken);
}

async function refused(): Promise<void> {
  const faults: Fault[] = ["issuer", "audience", "nonce", "party", "key", "expired", "nobody", "no token", "refused", "html", "document", "endpoint", "script", "clear"];
  for (const fault of faults) {
    const provider = new Provider();
    provider.fault = fault;
    show(fault, await signedIn(provider));
  }
  const provider = new Provider();
  show("state", await signedIn(provider, (back) => back.searchParams.set("state", "another")));
  show("no state", await signedIn(provider, (back) => back.searchParams.delete("state")));
  show("mix-up", await signedIn(provider, (back) => back.searchParams.set("iss", "https://evil.example")));
  show("no issuer", await signedIn(provider, (back) => back.searchParams.delete("iss")));
  show("no cookie", await signedIn(provider, (_, page) => page.cookies.delete("__Host-oauth")));
  show("denied", await signedIn(provider, (back) => back.searchParams.set("error", "access_denied")));
  show("no code", await signedIn(provider, (back) => back.searchParams.delete("code")));
  // Somebody sends the address of their own sign-in to a person that has started another one.
  const person = new Page();
  await clientOf(provider).authorize(person);
  const cookie = person.cookies.get("__Host-oauth") ?? "";
  show("another browser", await signedIn(provider, (_, page) => page.cookies.set("__Host-oauth", cookie)));
}

/** An issuer whose document anybody in the network may change is not asked. */
async function issuers(): Promise<void> {
  for (const issuer of ["http://id.example", "id.example", "ftp://id.example", "http://localhost:1"]) {
    const asked: string[] = [];
    const client = new OAuthClient(
      { provider: { issuer }, clientId: "me", clientSecret: "a secret", redirectUri: REDIRECT },
      async ({ url }) => {
        asked.push(url);
        return { status: 404, text: "" };
      },
    );
    const code = await client.authorize(new Page()).then(() => "good", codeOf);
    show(`issuer ${issuer}`, `${code} [${asked.join(" ")}]`);
  }
}

async function named(): Promise<void> {
  const provider = new Provider();
  for (const name of ["google", "github", "microsoft", "apple"] as const) {
    const response = await clientOf(provider, name).authorize(new Page());
    const { origin, pathname, searchParams } = new URL(response.headers.get("location") ?? "");
    show(name, `${origin}${pathname} ${searchParams.get("scope")} ${searchParams.has("nonce")}`);
  }
}

async function github(user: string, issuer = "https://github.com/login/oauth"): Promise<void> {
  const asked: string[] = [];
  const answers = new Map([
    ["/login/oauth/access_token", '{"access_token":"g1","token_type":"bearer","scope":"read:user"}'],
    ["/user", user],
  ]);
  const send = async (request: ProviderRequest): Promise<ProviderAnswer> => {
    const { pathname } = new URL(request.url);
    const authorization = request.headers.find(([name]) => name === "authorization");
    asked.push(`${pathname} ${authorization?.[1] ?? "-"}`);
    return { status: 200, text: answers.get(pathname) ?? "" };
  };
  const client = new OAuthClient(
    { provider: "github", clientId: "me", clientSecret: "a secret", redirectUri: REDIRECT },
    send,
  );
  const page = new Page();
  const response = await client.authorize(page);
  const state = new URL(response.headers.get("location") ?? "").searchParams.get("state") ?? "";
  page.url = new URL(`${REDIRECT}?code=c&state=${state}&iss=${encodeURIComponent(issuer)}`);
  try {
    const { profile, tokens } = await client.callback(page);
    show("profile", `${JSON.stringify(profile)} ${tokens.scope}`);
  } catch (error) {
    show("no profile", codeOf(error));
  }
  show("asked", asked.join(", "));
}

export async function run(): Promise<string> {
  await good();
  await refused();
  await issuers();
  await named();
  await github('{"id":42,"login":"ana","name":"Ana","email":null}');
  await github("<html>");
  await github("{}", "https://evil.example");
  return lines.join("\n");
}
