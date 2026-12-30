// `oauth.client` with a real issuer of OpenID Connect (047 FR-005): the program is its client and also the browser of who
// signs in, which follows the pages of the issuer until they come back.
import { type CookieJar, oauth, OAuthClient, type OAuthContext, OAuthError } from "rt:auth";
import { httpClient } from "rt:http";

const RETURN = "http://127.0.0.1:3000/auth/callback";
const COOKIE = "__Host-oauth";
const EMAIL = "ana@example.com";
/** The pages of an issuer from the first one to the return, with room to spare. */
const MOST_PAGES = 8;

class Browser implements CookieJar, OAuthContext {
  readonly cookies = this;
  readonly #values = new Map<string, string>();
  url = new URL(RETURN);

  get(name: string): string | undefined {
    return this.#values.get(name);
  }

  set(name: string, value: string): void {
    this.#values.set(name, value);
  }

  delete(name: string): void {
    this.#values.delete(name);
  }
}

const pages = httpClient({ allowPrivate: true, followRedirects: 0 });

/** The address after `url`: that of a redirect, or that of the form of a page once `password` is in it; null at the end. */
async function after(url: string, password: string): Promise<string | null> {
  const answer = await pages.get(url);
  const location = answer.headers.get("location");
  if (location !== null) {
    return new URL(location, url).href;
  }
  const [, action = ""] = /<form[^>]* action="([^"]*)"/.exec(await answer.text()) ?? [];
  const form = new URL(action.replaceAll("&amp;", "&"), url);
  const sent = await pages.post(form, {
    body: new URLSearchParams([["login", EMAIL], ["password", password]]),
  });
  await sent.text();
  const next = sent.headers.get("location");
  return next === null ? null : new URL(next, form).href;
}

/** Where the issuer sends the browser back; null when it does not take the password. */
async function returned(begin: string, password: string): Promise<URL | null> {
  let url: string | null = begin;
  for (let page = 0; page < MOST_PAGES && url !== null; page += 1) {
    if (url.startsWith(RETURN)) {
      return new URL(url);
    }
    url = await after(url, password);
  }
  return null;
}

async function begun(client: OAuthClient, browser: Browser): Promise<string> {
  const answer = await client.authorize(browser, { loginHint: EMAIL });
  return answer.headers.get("location") ?? "";
}

async function refusal(work: Promise<unknown>): Promise<string> {
  try {
    await work;
    return "accepted";
  } catch (error) {
    return error instanceof OAuthError ? `${error.code} ${error.reason ?? "-"}` : String(error);
  }
}

/** Signs somebody in with `issuer`, asks for new tokens, and tries what it has to refuse. */
export async function signIns(issuer: string): Promise<string[]> {
  const options = { provider: { issuer }, clientId: "rt", redirectUri: RETURN };
  const scopes = ["openid", "email", "profile", "offline_access"];
  const client = oauth.client({ ...options, clientSecret: "test", scopes });
  const browser = new Browser();
  browser.url = await returned(await begun(client, browser), "test") ?? browser.url;
  const cookie = browser.get(COOKIE) ?? "";
  const { tokens, idToken } = await client.callback(browser);
  const lines = [`${idToken?.email} ${idToken?.name} ${idToken?.aud} ${idToken?.iss === issuer}`];
  const again = await client.refresh(tokens.refreshToken ?? "");
  lines.push(`${again.accessToken !== ""} ${again.accessToken !== tokens.accessToken}`);

  // The issuer has already given the tokens of this code.
  browser.set(COOKIE, cookie);
  lines.push(await refusal(client.callback(browser)));
  lines.push(String(await returned(await begun(client, new Browser()), "wrong")));

  // The address of the sign-in of one browser, in another that has begun its own.
  const [one, other] = [new Browser(), new Browser()];
  await begun(client, other);
  other.url = await returned(await begun(client, one), "test") ?? other.url;
  lines.push(await refusal(client.callback(other)));

  // The code of a client in another one, whose secret is wrong.
  const wrong = oauth.client({ ...options, clientSecret: "wrong" });
  const last = new Browser();
  last.url = await returned(await begun(wrong, last), "test") ?? last.url;
  lines.push(await refusal(wrong.callback(last)));
  return lines;
}
