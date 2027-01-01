// The reference builds, and the IR that a project gets of them.
import { Bytes } from "rt:bytes";
import { sign } from "rt:crypto";
import { base64, hex } from "rt:encoding";
import { sql } from "rt:sql";
import { expect, test } from "rt:test";

import { checksumOf, compiledText, digestOf } from "../src/lib/seal.ts";
import { currentSigner } from "../src/server/keys.ts";
import type { Target } from "../src/server/sandbox.ts";
import { next } from "../src/workers/builds.ts";
import { manifest, publisher, type Registry, withRegistry } from "./support/registry.ts";

const IR = "/api/v1/packages/acme/dates/1.0.0/ir";
const BOTH: Target[] = ["linux-x64", "linux-arm64"];

interface Row {
  target: string;
  state: string;
  tests: string | null;
}

async function states(): Promise<string[]> {
  const rows = await sql<Row>`select target, state, tests from builds order by id`;
  return rows.map(({ target, state, tests }) => `${target} ${state} ${tests ?? "-"}`);
}

async function published(registry: Registry): Promise<void> {
  const { token } = await publisher("acme");
  expect((await registry.publish(token, manifest())).status).toBe(202);
}

test("each version is built for each architecture, and its IR is downloaded", async () => {
  await withRegistry(async (registry) => {
    await published(registry);
    expect(await states()).toEqual(["linux-x64 queued -", "linux-arm64 queued -"]);
    expect((await registry.ask("GET", `${IR}/linux-x64?toolchain=1.0.0`)).status).toBe(404);
    expect(await next(BOTH)).toBe(true);
    expect(await next(BOTH)).toBe(true);
    expect(await next(BOTH)).toBe(false);
    expect(await states()).toEqual(["linux-x64 passed passed", "linux-arm64 passed passed"]);

    const answer = await registry.ask("GET", `${IR}/linux-x64?toolchain=1.0.0`);
    const bytes = Bytes.from(await answer.bytes());
    expect(answer.status).toBe(200);
    expect(bytes.toText()).toContain("ir.tar.zst of ");
    const hash = base64.encode(hex.decode(digestOf(checksumOf(bytes))));
    expect(answer.headers.get("repr-digest")).toBe(`sha-256=:${hash}:`);
    const [key, built = "", value = ""] = (answer.headers.get("rt-signature") ?? "").split(" ");
    const [version] = await sql<{ checksum: string }>`select checksum from versions`;
    const covered = compiledText({
      name: "@acme/dates",
      version: "1.0.0",
      source: version?.checksum ?? "",
      target: "linux-x64",
      toolchain: "1.0.0",
      checksum: checksumOf(bytes),
      built,
    });
    const { id, publicKey } = currentSigner();
    expect(key).toBe(id);
    expect(sign.ed25519.verify(publicKey, covered, base64.decode(value))).toBe(true);
    expect((await registry.ask("GET", `${IR}/linux-x64?toolchain=2.0.0`)).status).toBe(404);
    expect((await registry.ask("GET", `${IR}/windows-x64?toolchain=1.0.0`)).status).toBe(404);

    const documents = await sql<{ count: i64 }>`select count(*) as count from documents`;
    expect(Number(documents.at(0)?.count ?? 0)).toBe(1);
    const scripts = registry.engine.made.map(({ script }) => script);
    expect(scripts).toEqual(["verify", "build", "test", "build", "test"]);
    const [, build] = registry.engine.made;
    expect(build?.environment ?? []).toEqual([
      "REGISTRY=http://registry:3000",
      "PACKAGE=@acme/dates",
      "VERSION=1.0.0",
      "TOOLCHAIN=1.0.0",
    ]);
    expect(registry.engine.removed.length).toBe(5);
  });
});

test("a version whose tests fail has no IR, and one without tests has it", async () => {
  await withRegistry(async (registry) => {
    await published(registry);
    registry.engine.testCode = 1;
    await next(["linux-x64"]);
    registry.engine.testCode = 66;
    await next(["linux-arm64"]);
    expect(await states()).toEqual(["linux-x64 failed failed", "linux-arm64 passed none"]);
    expect((await registry.ask("GET", `${IR}/linux-x64?toolchain=1.0.0`)).status).toBe(404);
    expect((await registry.ask("GET", `${IR}/linux-arm64?toolchain=1.0.0`)).status).toBe(200);
    const [row] = await sql<{ log: string }>`select log from builds order by id limit 1`;
    expect(row?.log).toBe("build ended\n\ntest ended\n");
  });
});

test("a build waits while the image has another rt", async () => {
  await withRegistry(async (registry) => {
    await published(registry);
    registry.engine.buildCode = 78;
    await expect(next(BOTH)).rejects.toThrow("build ended");
    const tried = await sql<{ id: i64 }>`select id from builds where attempts > 0`;
    expect(tried.length).toBe(0);
    expect(await states()).toEqual(["linux-x64 queued -", "linux-arm64 queued -"]);
    // The one that waits since the `rt` of before is for the one of now.
    await sql`update builds set toolchain = '0.9.0'`.exec();
    registry.engine.buildCode = 0;
    expect(await next(BOTH)).toBe(true);
    expect(await states()).toEqual(["linux-x64 passed passed", "linux-arm64 queued -"]);
    expect((await registry.ask("GET", `${IR}/linux-x64?toolchain=1.0.0`)).status).toBe(200);
  });
});

test("a build whose worker is gone is taken again, three times at most", async () => {
  await withRegistry(async (registry) => {
    await published(registry);
    const lost = async (attempts: number): Promise<void> => {
      await sql`
        update builds set state = 'running', attempts = ${attempts},
          claimed_at = now() - interval '11 minutes'
      `.exec();
    };
    await lost(1);
    expect(await next(BOTH)).toBe(true);
    await lost(3);
    expect(await next(BOTH)).toBe(false);
    expect(await states()).toEqual(["linux-x64 failed passed", "linux-arm64 failed -"]);
    await sql`update builds set state = 'running', attempts = 1, claimed_at = now()`.exec();
    expect(await next(BOTH)).toBe(false);
  });
});
