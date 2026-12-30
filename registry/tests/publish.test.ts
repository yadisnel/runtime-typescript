import { Bytes } from "rt:bytes";
import { sign } from "rt:crypto";
import { base64 } from "rt:encoding";
import { sql } from "rt:sql";
import { expect, test } from "rt:test";
import { validate } from "rt:validate";

import { checksumOf, signedText, signerId } from "../src/lib/seal.ts";
import { archive } from "./support/engine.ts";
import { KEY, manifest, publisher, withRegistry } from "./support/registry.ts";

interface Listed {
  name: string;
  description: string;
  versions: {
    version: string;
    checksum: string;
    dependencies: unknown;
    yanked: boolean;
    published: string;
    provenance: "verified" | "unverified";
    signature: { key: string; value: string };
  }[];
}

const DATES = "/api/v1/packages/acme/dates";

test("a package is published, listed, signed and downloaded", async () => {
  await withRegistry(async (registry) => {
    const { token } = await publisher("acme");
    const given = manifest();
    const checksum = checksumOf(Bytes.from(archive(given)));
    const answer = await registry.publish(token, given);
    expect(`${answer.status} ${await answer.text()}`).toBe(`202 {"checksum":"${checksum}"}`);

    const listed = await registry.ask("GET", DATES);
    const found = validate<Listed>(JSON.parse(await listed.text()));
    expect([found.name, found.description]).toEqual(["@acme/dates", "Reads the days"]);
    const [version] = found.versions;
    expect(found.versions.length).toBe(1);
    expect(version?.checksum).toBe(checksum);
    expect(JSON.stringify(version?.dependencies)).toBe("{\"@acme/zones\":\"^1.2\"}");
    expect([version?.yanked, version?.provenance]).toEqual([false, "unverified"]);

    const { signature = { key: "", value: "" }, published = "" } = version ?? {};
    expect(signature.key).toBe(signerId(KEY.publicKey));
    const text = signedText({
      name: "@acme/dates",
      version: "1.0.0",
      checksum,
      published,
      provenance: "unverified",
    });
    expect(sign.ed25519.verify(KEY.publicKey, text, base64.decode(signature.value))).toBe(true);

    const file = await registry.ask("GET", `${DATES}/1.0.0/archive`);
    expect(file.headers.get("content-type")).toBe("application/zstd");
    expect(file.headers.get("cache-control") ?? "").toContain("immutable");
    expect(checksumOf(Bytes.from(await file.bytes()))).toBe(checksum);
  });
});

test("the container of a check has no rights and leaves", async () => {
  await withRegistry(async (registry) => {
    const { token } = await publisher("acme");
    await registry.publish(token, manifest());
    const [made] = registry.engine.made;
    expect(made?.script).toBe("verify");
    for (const part of [
      "\"CapDrop\":[\"ALL\"]",
      "\"SecurityOpt\":[\"no-new-privileges:true\"]",
      "\"User\":\"10001:10001\"",
      "\"NetworkMode\":\"rt-registry\"",
      "\"PidsLimit\":",
      "\"Memory\":",
    ]) {
      expect(made?.json ?? "").toContain(part);
    }
    expect(registry.engine.removed.length).toBe(1);
  });
});

test("a version is published once, whatever follows its +", async () => {
  await withRegistry(async (registry) => {
    const { token } = await publisher("acme");
    expect((await registry.publish(token, manifest())).status).toBe(202);
    const refused = async (version: string): Promise<string> => {
      const again = await registry.publish(token, {
        ...manifest(),
        version,
        description: "Another",
      });
      return `${again.status} ${await again.text()}`;
    };
    expect(await refused("1.0.0")).toContain("409 ");
    expect(await refused("1.0.0+other")).toContain("exists, and a version does not change");
    // Two at once: the table lets one in.
    const two = ["one", "two"].map((description) =>
      registry.publish(token, { ...manifest(), version: "1.1.0", description }));
    const codes = (await Promise.all(two)).map(({ status }) => status);
    expect(codes.toSorted((a, b) => a - b)).toEqual([202, 409]);
  });
});

test("a package that is wrong is refused with its reason", async () => {
  await withRegistry(async (registry) => {
    const { token } = await publisher("acme");
    const headers: [string, string][] = [
      ["authorization", `Bearer ${token}`],
      ["content-type", "application/zstd"],
    ];
    const wrong = await registry.ask("PUT", `${DATES}/1.0.0`, { headers, body: "nothing" });
    expect(wrong.status).toBe(422);
    expect(await wrong.text()).toContain("\"detail\":\"the package has a wrong archive\"");
    const other = await registry.publish(token, manifest(), "acme/other/1.0.0");
    expect(`${other.status} ${await other.text()}`).toContain("422");
    const version = await registry.publish(token, manifest(), "acme/dates/2.0.0");
    expect(version.status).toBe(422);
    const none = await registry.publish(token, manifest(), "acme/dates/two");
    expect(none.status).toBe(422);
    expect((await registry.ask("GET", DATES)).status).toBe(404);
  });
});

test("only who may publish in a scope does it", async () => {
  await withRegistry(async (registry) => {
    const { account, token } = await publisher("acme", ["publish"]);
    const { token: eve } = await publisher("eve");
    const { token: reader } = await publisher("tools", ["yank"]);
    expect((await registry.publish("rtr_nothing", manifest())).status).toBe(401);
    expect((await registry.publish(eve, manifest())).status).toBe(403);
    const tool = { ...manifest(), name: "@tools/a" };
    expect((await registry.publish(reader, tool)).status).toBe(403);
    expect((await registry.publish(token, manifest(), "_/dates/1.0.0")).status).toBe(403);
    const anonymous = await registry.ask("PUT", `${DATES}/1.0.0`, { body: "x" });
    expect(anonymous.status).toBe(401);
    expect(anonymous.headers.get("www-authenticate")).toBe("Bearer");

    expect((await registry.publish(token, manifest())).status).toBe(202);
    const yank = await registry.send(
      "PUT",
      `${DATES}/1.0.0/yanked`,
      { yanked: true },
      [["authorization", `Bearer ${token}`]],
    );
    expect(yank.status).toBe(403);
    // Somebody who left the scope has a token that does nothing.
    await sql`delete from members where account = ${account}::text::uuid`.exec();
    const left = await registry.publish(token, { ...manifest(), version: "1.0.1" });
    expect(left.status).toBe(403);
  });
});

test("a version that is withdrawn stays for the locks", async () => {
  await withRegistry(async (registry) => {
    const { token } = await publisher("acme");
    await registry.publish(token, manifest());
    await registry.publish(token, {
      ...manifest(),
      version: "1.1.0",
      description: "Reads the hours",
    });
    const yank = async (version: string, yanked: boolean): Promise<number> => {
      const headers: [string, string][] = [["authorization", `Bearer ${token}`]];
      const path = `${DATES}/${version}/yanked`;
      return (await registry.send("PUT", path, { yanked }, headers)).status;
    };
    const search = (): Promise<string> => registry.text("/api/v1/search?q=dates");
    expect(await search()).toContain("\"version\":\"1.1.0\"");
    expect(await yank("1.1.0", true)).toBe(204);
    expect(await search()).toContain("\"description\":\"Reads the days\",\"version\":\"1.0.0\"");
    expect((await registry.ask("GET", `${DATES}/1.1.0/archive`)).status).toBe(200);
    expect(await yank("1.0.0", true)).toBe(204);
    expect(await search()).toContain("{\"total\":0,");
    expect(await yank("1.1.0", false)).toBe(204);
    expect(await search()).toContain("\"version\":\"1.1.0\"");
    expect(await yank("9.0.0", true)).toBe(404);
  });
});

test("a search finds names, keywords and descriptions", async () => {
  await withRegistry(async (registry) => {
    const { token } = await publisher("acme");
    await registry.publish(token, manifest());
    const zones = {
      ...manifest(),
      name: "@acme/time-zones",
      description: "Where the sun is",
      keywords: ["clock"],
    };
    await registry.publish(token, zones);
    const found = async (query: string): Promise<string[]> => {
      const text = await registry.text(`/api/v1/search?${query}`);
      return text.split("\"name\":\"").slice(1).map((part) => part.slice(0, part.indexOf("\"")));
    };
    expect(await found("q=dates")).toEqual(["@acme/dates"]);
    expect(await found("q=reading+day")).toEqual(["@acme/dates"]);
    expect(await found("q=zones")).toEqual(["@acme/time-zones"]);
    expect(await found("q=clock")).toEqual(["@acme/time-zones"]);
    expect(await found("q=nothing")).toEqual([]);
    expect((await found("")).length).toBe(2);
    expect(await found("page=2")).toEqual([]);
    expect(await registry.text("/api/v1/search?page=2")).toContain("{\"total\":2,\"page\":2");
  });
});
