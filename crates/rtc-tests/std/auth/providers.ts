// @http
// `jwks.remote` and `oauth.client` over the client of HTTP (047 T006), against the server of the test, which is no provider.
import { type JwksError, jwks, jwt, JwtError, oauth, OAuthError } from "rt:auth";
import { Ctx } from "rt:http";

const SERVER = "http://127.0.0.1:8080";

async function failure(run: () => Promise<void>): Promise<string> {
  try {
    await run();
    return "no error";
  } catch (error) {
    if (error instanceof OAuthError || error instanceof JwtError) {
      return error.code;
    }
    return error instanceof Error ? (error as JwksError).code : "another";
  }
}

function asked(): Ctx {
  return Ctx.of(new Request("https://app.example/sign-in"), {});
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  const token = await jwt.sign({ name: "ana" }, "a secret of the test");
  for (const path of ["/json", "/status/404"]) {
    const keys = jwks.remote(`${SERVER}${path}`);
    lines.push(`keys of ${path}: ${await failure(async () => {
      await jwt.verify<object>(token, keys);
    })}`);
  }
  const options = { clientId: "me", clientSecret: "a secret", redirectUri: "https://app.example/return" };
  const google = oauth.client({ provider: "google", ...options });
  const ctx = asked();
  const answer = await google.authorize(ctx, { loginHint: "ana@example.com" });
  const to = new URL(answer.headers.get("location") ?? "");
  lines.push(`${answer.status} ${to.origin}${to.pathname} ${to.searchParams.get("client_id")} ${to.searchParams.get("login_hint")}`);
  lines.push(`${ctx.cookies.get("__Host-oauth") !== undefined}`);
  const nobody = oauth.client({ provider: { issuer: SERVER }, ...options });
  lines.push(`no provider: ${await failure(async () => {
    await nobody.authorize(asked());
  })}`);
  return lines.join("\n");
}
