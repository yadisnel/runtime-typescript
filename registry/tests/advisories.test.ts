import { sql } from "rt:sql";
import { expect, test } from "rt:test";

import { manifest, person, publisher, session, withRegistry } from "./support/registry.ts";

const FEED = "/api/v1/advisories";
const PROBLEM = {
  package: "@acme/dates",
  affected: ">=1.0.0 <1.0.1",
  fixed: "1.0.1",
  severity: "high",
  description: "A long text stops the process.",
};

test("an administrator writes the feed that rt audit reads", async () => {
  await withRegistry(async (registry) => {
    const { token, account } = await publisher("acme");
    await registry.publish(token, manifest());
    const admin = [await session(await person("root@example.com", true))];
    const send = async (method: string, path: string, body: object): Promise<string> => {
      const answer = await registry.send(method, path, body, admin);
      return `${answer.status} ${await answer.text()}`;
    };
    expect(await registry.text(FEED)).toBe("200 {\"advisories\":[]}");
    const year = new Date().getUTCFullYear();
    expect(await send("POST", FEED, PROBLEM)).toContain(`201 {"id":"RTSA-${year}-0001"`);
    const { fixed: _, ...open } = PROBLEM;
    expect(await send("POST", FEED, open)).toContain(`"id":"RTSA-${year}-0002"`);
    const feed = await registry.text(FEED);
    expect(feed).toContain(JSON.stringify({ id: `RTSA-${year}-0001`, ...PROBLEM }).slice(0, 80));
    expect(feed.split("\"fixed\"").length - 1).toBe(1);

    const path = `${FEED}/RTSA-${year}-0001`;
    expect(await send("PUT", path, { ...PROBLEM, severity: "low" })).toContain(
      "\"severity\":\"low\"",
    );
    expect(await send("PUT", path, { ...PROBLEM, withdrawn: true })).toContain("200 ");
    expect((await registry.text(FEED)).includes("0001")).toBe(false);
    expect(await send("PUT", `${FEED}/RTSA-2000-0001`, PROBLEM)).toContain("404 ");

    // Only an administrator, with their second factor.
    const others = [await session(account)];
    expect((await registry.send("POST", FEED, PROBLEM, others)).status).toBe(403);
    expect((await registry.send("POST", FEED, PROBLEM, [])).status).toBe(401);
  });
});

test("an advisory has a package, a requirement and a version", async () => {
  await withRegistry(async (registry) => {
    const { token } = await publisher("acme");
    await registry.publish(token, manifest());
    const admin = [await session(await person("root@example.com", true))];
    const status = async (advisory: object): Promise<number> =>
      (await registry.send("POST", FEED, advisory, admin)).status;
    expect(await status({ ...PROBLEM, package: "@acme/other" })).toBe(404);
    expect(await status({ ...PROBLEM, package: "dates" })).toBe(404);
    expect(await status({ ...PROBLEM, affected: "some" })).toBe(422);
    expect(await status({ ...PROBLEM, fixed: "1.0" })).toBe(422);
  });
});

test("the feed has the problems of rt itself", async () => {
  await withRegistry(async (registry) => {
    const admin = [await session(await person("root@example.com", true))];
    const problem = { ...PROBLEM, package: "rt" };
    const answer = await registry.send("POST", FEED, problem, admin);
    expect(answer.status).toBe(201);
    expect(await registry.text(FEED)).toContain("\"package\":\"rt\"");
    const { id } = await sql<{ id: string }>`select id from advisories`.one();
    const changed = { ...problem, severity: "low" };
    expect((await registry.send("PUT", `${FEED}/${id}`, changed, admin)).status).toBe(200);
    const page = await registry.text("/advisories");
    expect(page).toContain("<span class=\"name\">rt</span>");
    expect(page.includes("href=\"/rt\"")).toBe(false);
  });
});

test("the feed gives only what is new from an instant on", async () => {
  await withRegistry(async (registry) => {
    const { token } = await publisher("acme");
    await registry.publish(token, manifest());
    const admin = [await session(await person("root@example.com", true))];
    await registry.send("POST", FEED, PROBLEM, admin);
    await sql`update advisories set updated_at = '2026-06-01T00:00:00Z'`.exec();
    await registry.send("POST", FEED, { ...PROBLEM, severity: "critical" }, admin);
    const from = await registry.text(`${FEED}?since=2026-06-01T00:00:01Z`);
    expect(from.includes("\"high\"")).toBe(false);
    expect(from).toContain("\"critical\"");
    expect(await registry.text(`${FEED}?since=2026-06-01T00:00:00Z`)).toContain("\"high\"");
  });
});
