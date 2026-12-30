// The web pages, as a browser without JavaScript gets them (061 T003).
import { totp } from "rt:auth";
import { Bytes } from "rt:bytes";
import { base32 } from "rt:encoding";
import { mail } from "rt:mail";
import { sql } from "rt:sql";
import { expect, test } from "rt:test";
import { validate } from "rt:validate";

import { useMailer } from "../src/server/links.tsx";
import { keep } from "../src/server/objects.ts";
import { begin, check } from "../src/server/second_factor.ts";
import { next } from "../src/workers/builds.ts";
import { manifest, person, publisher, type Registry, withRegistry } from "./support/registry.ts";
import { type Page, Visitor } from "./support/visitor.ts";

const README = "# Dates\n\nReads <script>alert(1)</script> and [here](javascript:alert).\n";
const DOCS = {
  modules: [
    {
      name: "@acme/dates",
      path: "src/mod.ts",
      text: "Reads the **days**.",
      items: [
        {
          name: "parse",
          kind: "function",
          signature: "function parse(text: string): Day",
          text: "Reads a day.",
          params: [{ name: "text", text: "The day." }],
          returns: "The day that it says.",
          throws: [{ type: "RangeError", text: "When it is no day." }],
          examples: ["parse(\"2026-12-30\");"],
          deprecated: null,
          tags: [],
          from: null,
          members: [],
        },
      ],
    },
    { name: "@acme/dates/zones", path: "src/zones.ts", text: "The zones.", items: [] },
  ],
};

function has(page: Page, ...texts: string[]): void {
  for (const text of texts) {
    expect(page.text).toContain(text);
  }
}

async function published(registry: Registry): Promise<{ account: string; token: string }> {
  const who = await publisher("acme");
  const answer = await registry.publish(
    who.token,
    manifest("1.0.0", "Reads the days", null, README),
  );
  expect(answer.status).toBe(202);
  return who;
}

test("the first page and the search find a package", async () => {
  await withRegistry(async (registry) => {
    const visitor = new Visitor(registry);
    has(await visitor.open("/"), "There are no packages yet");
    await published(registry);
    has(await visitor.open("/"), "Recently published", "href=\"/@acme/dates\"");
    has(
      await visitor.open("/search?q=calendar"),
      "1 package",
      "href=\"/@acme/dates\"",
      "value=\"calendar\"",
    );
    has(await visitor.open("/search?q=%22%3E%3Cb%3E"), "No packages found", "&quot;&gt;&lt;b&gt;");
    const spanish = await new Visitor(registry, "es").open("/search");
    has(spanish, "<html lang=\"es\"", "1 paquete", "Buscar paquetes");
  });
});

test("the page of a package has its readme, its versions and its dependencies", async () => {
  await withRegistry(async (registry) => {
    const { token } = await published(registry);
    const visitor = new Visitor(registry);
    const page = await visitor.open("/@acme/dates");
    expect(page.status).toBe(200);
    has(page, "rt add @acme/dates", "Reads the days", "href=\"/@acme/zones\"", "^1.2");
    has(page, "Not verified", "linux-x64", "Waiting", "href=\"https://git.example/acme/dates\"");
    has(page, "&lt;script&gt;alert(1)&lt;/script&gt;");
    expect(page.text.includes("javascript:")).toBe(false);

    // The version of the page is the one of the search, which is not one that comes before another.
    await registry.publish(token, manifest("1.1.0-beta.1", "Too early"));
    const same = await visitor.open("/@acme/dates");
    has(same, "1.1.0-beta.1", "/@acme/dates/1.0.0/docs");
    expect(same.text.includes("Too early")).toBe(false);

    registry.engine.testCode = 1;
    await next(["linux-x64"]);
    has(await visitor.open("/@acme/dates"), "Failed", "Its tests fail", "test ended");

    const headers: [string, string][] = [["authorization", `Bearer ${token}`]];
    await Promise.all(["1.0.0", "1.1.0-beta.1"].map(async (version) => {
        const path = `/api/v1/packages/acme/dates/${version}/yanked`;
        const answer = await registry.send("PUT", path, { yanked: true }, headers);
        expect(answer.status < 300).toBe(true);
      }));
    has(await visitor.open("/@acme/dates"), "All the versions of this package are withdrawn");
  });
});

test("what does not exist has its page, with the status 404", async () => {
  await withRegistry(async (registry) => {
    await published(registry);
    const visitor = new Visitor(registry);
    const paths = ["/nothing", "/@acme/nothing", "/acme/dates", "/@acme/dates/9.9.9/docs"];
    for (const page of await Promise.all(paths.map((path) => visitor.open(path)))) {
      expect(page.status).toBe(404);
      has(page, "This page does not exist");
    }
  });
});

test("the documentation of a version comes with its build", async () => {
  await withRegistry(async (registry) => {
    await published(registry);
    const visitor = new Visitor(registry);
    const path = "/@acme/dates/1.0.0/docs";
    has(await visitor.open(path), "There is no documentation yet");
    await next(["linux-x64"]);
    // The engine of the tests writes no JSON, and a page with a wrong one does not fail.
    const { key } = await keep("documents", Bytes.from(JSON.stringify(DOCS)), "application/json");
    await sql`update documents set json_key = ${key}`.exec();
    const page = await visitor.open(path);
    has(page, "<strong>days</strong>", "function parse(text: string): Day", "RangeError");
    has(page, "href=\"#parse\"", "The day that it says.", "parse(\"2026-12-30\");");
    has(await visitor.open(`${path}?module=src%2Fzones.ts`), "The zones.", "exports nothing");
    expect((await visitor.open(`${path}?module=other.ts`)).status).toBe(404);
  });
});

test("somebody sets up their second factor and makes a scope", async () => {
  await withRegistry(async (registry) => {
    const visitor = new Visitor(registry);
    has(await visitor.open("/account"), "Continue with GitHub");
    await visitor.signIn(await person("ann@example.com"), false);
    const first = await visitor.open("/account");
    const key = /<code>([A-Z2-7 ]+)<\/code>/.exec(first.text)?.[1] ?? "";
    has(await visitor.send(first, "Check the code", [["code", "abc"]]), "The code is wrong", key);
    const code = totp.generate(base32.decode(key.replaceAll(" ", "")));
    const account = await visitor.send(first, "Check the code", [["code", code]]);
    has(account, "You have no scopes yet", "You have no tokens");
    expect(account.text.includes(key)).toBe(false);

    has(
      await visitor.send(account, "Create the scope", [["name", "Upper"]]),
      "role=\"alert\"",
      "Upper",
    );
    const scope = await visitor.send(account, "Create the scope", [["name", "acme"]]);
    expect(scope.path).toBe("/account/scopes/acme");
    has(scope, "ann@example.com (You)", "Owner");
    has(await visitor.send(account, "Create the scope", [["name", "acme"]]), "This name is taken");
  });
});

test("somebody signs in with a link that works once and in their browser", async () => {
  await withRegistry(async (registry) => {
    const mailer = mail.test();
    useMailer(mailer);
    const link = (): string => {
      const text = mailer.sent.at(-1)?.text ?? "";
      return /https:\/\/registry\.test(\/account\/link\/open\?token=[\w-]+)/.exec(text)?.[1] ?? "";
    };
    await person("ann@example.com");
    const [ann, eve] = [new Visitor(registry), new Visitor(registry)];
    const gate = await ann.open("/device");
    const known = await ann.send(gate, "Send me a link", [["email", "Ann@example.com"]]);
    has(known, "Check your email");
    const first = link();
    // The page is the same for an address without an account.
    const unknown = await eve.send(await eve.open("/account"), "Send me a link", [
      ["email", "eve@example.com"],
    ]);
    expect(unknown.text.replace(/nonce="[^"]*"/g, "")).toBe(
      known.text.replace(/nonce="[^"]*"/g, ""),
    );

    has(await eve.open(first), "This link does not work");
    const page = await ann.open(first);
    expect(page.path).toBe("/device");
    has(page, "Set up two-step verification");
    has(await new Visitor(registry, "es").open(first), "Este enlace no funciona");
    has(await ann.open(first), "This link does not work");
    const rows = await sql<{ email: string }>`select email from accounts order by email`;
    expect(rows.map(({ email }) => email)).toEqual(["ann@example.com"]);
    has(await eve.open(link()), "Set up two-step verification");

    const other = new Visitor(registry);
    const form = await other.open("/account");
    const wrong = await other.send(form, "Send me a link", [["email", "a@b.example, c@d.example"]]);
    expect(wrong.text.includes("Check your email")).toBe(false);
    expect(mailer.sent.length).toBe(2);
  });
});

test("an owner adds somebody to a scope and takes them out", async () => {
  await withRegistry(async (registry) => {
    const { account } = await publisher("acme");
    await person("bob@example.com");
    const visitor = new Visitor(registry);
    await visitor.signIn(account);
    const page = await visitor.open("/account/scopes/acme");
    const add = async (email: string): Promise<Page> =>
      await visitor.send(page, "Add", [["email", email], ["role", "publisher"]]);
    has(await add("eve@example.com"), "Nobody with this address");
    const both = await add("bob@example.com");
    has(both, "bob@example.com", "Publisher");
    expect((await visitor.send(both, "Remove")).text.includes("bob@example.com")).toBe(false);
    has(await visitor.send(page, "Leave the scope"), "A scope needs at least one owner");

    const other = new Visitor(registry);
    has(await other.open("/account/scopes/acme"), "Continue with GitHub");
    await other.signIn(await person("eve@example.com"));
    expect((await other.open("/account/scopes/acme")).status).toBe(404);
  });
});

test("somebody connects a computer, sees its token and cancels it", async () => {
  await withRegistry(async (registry) => {
    const { account } = await publisher("acme");
    const visitor = new Visitor(registry);
    await visitor.signIn(account);
    const started = async (): Promise<string> => {
      const answer = await registry.form("/api/v1/device/code", [["client_id", "rt"]]);
      return validate<{ user_code: string }>(JSON.parse(await answer.text())).user_code;
    };
    const page = await visitor.open("/device");
    const allow = async (code: string): Promise<Page> =>
      await visitor.send(page, "Connect the computer", [
        ["code", code],
        ["scope", "acme"],
        ["use", "both"],
        ["days", "30"],
      ]);
    has(await allow("BBBB-BBBB"), "This code does not exist");
    has(await allow(await started()), "The computer is connected");
    const code = await started();
    has(await visitor.send(page, "Refuse the code", [["code", code]]), "You have refused the code");
    has(await visitor.send(page, "Refuse the code", [["code", code]]), "This code does not exist");

    const tokens = await visitor.open("/account");
    has(tokens, "@acme: publish, withdraw versions", "Not used yet");
    has(await visitor.send(tokens, "Cancel"), "You have no tokens");
  });
});

test("a form of a session without the second factor changes nothing", async () => {
  await withRegistry(async (registry) => {
    const account = await person("ann@example.com");
    const uri = await begin(account, "ann@example.com");
    const secret = base32.decode(new URL(uri).searchParams.get("secret") ?? "");
    await check(account, totp.generate(secret));
    const visitor = new Visitor(registry);
    await visitor.signIn(account);
    const page = await visitor.open("/account");
    await visitor.signIn(account, false);
    has(await visitor.send(page, "Create the scope", [["name", "acme"]]), "Two-step verification");
    expect((await sql`select name from scopes`).length).toBe(0);
  });
});

test("an administrator publishes an advisory, changes it and takes it out", async () => {
  await withRegistry(async (registry) => {
    const { account } = await published(registry);
    const visitor = new Visitor(registry);
    has(await visitor.open("/advisories"), "There are no advisories");
    await visitor.signIn(await person("root@example.com", true));
    const form = await visitor.open("/advisories/new");
    const fields: [string, string][] = [
      ["package", "@acme/dates"],
      ["affected", "<1.0.1"],
      ["fixed", ""],
      ["severity", "critical"],
      ["description", "A long text stops the process."],
    ];
    const wrong = [
      ["affected", "all"] as [string, string],
      ...fields.filter(([name]) => name !== "affected"),
    ];
    has(await visitor.send(form, "Publish the advisory", wrong), "are not written correctly");
    const list = await visitor.send(form, "Publish the advisory", fields);
    has(list, "Critical", "&lt;1.0.1", "No version fixes it yet", "Edit");
    has(await visitor.open("/advisories?severity=low"), "There are no advisories");
    const reader = new Visitor(registry);
    has(await reader.open("/@acme/dates"), "Security advisory");
    expect((await reader.open("/advisories")).text.includes(">Edit<")).toBe(false);

    const [, id = ""] = /(RTSA-\d{4}-\d{4})/.exec(list.text) ?? [];
    const edit = await visitor.open(`/advisories/${id}`);
    const gone = await visitor.send(edit, "Save the changes", [...fields, ["withdrawn", "true"]]);
    has(gone, "There are no advisories");

    await reader.signIn(account);
    const refused = await reader.open("/advisories/new");
    expect(refused.status).toBe(403);
    has(refused, "You cannot open this page");
  });
});
