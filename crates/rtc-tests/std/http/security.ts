// The headers that protect who reads the answers of a folder, over the ones that the server adds (033 FR-010).
import { Ctx, type SecurityHeaderOptions, securityHeaders } from "rt:http";
import { Duration } from "rt:time";
import { through } from "rt:web/middleware";

async function shown(all: SecurityHeaderOptions[], own: [string, string][]): Promise<string> {
  const ctx = Ctx.of(new Request("https://a.example/"), {});
  const answer = await through(ctx, all.map(securityHeaders), async () => new Response(null, { headers: own }));
  return [...ctx.answered(answer)].map(([name, value]) => `${name}: ${value}`).join("\n");
}

function refused(options: SecurityHeaderOptions): string {
  try {
    securityHeaders(options);
    return "taken";
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "another";
  }
}

export async function run(): Promise<string> {
  const none = { csp: false, hsts: false, frame: false, referrerPolicy: false, openerPolicy: false } as const;
  const all: SecurityHeaderOptions = {
    csp: "script-src 'nonce-{nonce}'",
    hsts: Duration.days(2),
    frame: "deny",
    referrerPolicy: "no-referrer",
    openerPolicy: "unsafe-none",
  };
  return [
    `nothing: [${await shown([{}], [])}]`,
    await shown([all], []),
    await shown([none], []),
    // The folder inside goes after the one that has it, and the handler after both.
    await shown([all, { frame: "sameorigin", csp: false }], [["referrer-policy", "same-origin"]]),
    refused({ csp: "a\nb" }),
    `nonce: [${Ctx.of(new Request("https://a.example/"), {}).cspNonce}]`,
  ].join("\n--\n");
}
