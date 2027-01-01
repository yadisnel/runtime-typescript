import { Bytes } from "rt:bytes";
// A registry of a test: its server with an empty database, and people with their tokens and their sessions.
import { HashMap } from "rt:collections";
import { random, sign } from "rt:crypto";
import { base64 } from "rt:encoding";
import { sql, transaction } from "rt:sql";
import { type MockFetch, type TestServer, testServer } from "rt:test";

import { prove, signIn } from "../../src/server/accounts.ts";
import { create } from "../../src/server/scopes.ts";
import { type Action, grant } from "../../src/server/tokens.ts";
import { archive, Engine } from "./engine.ts";

export interface Manifest {
  name: string;
  version: string;
  description: string;
  license: string;
  repository: string;
  keywords: string[];
  rt: string;
  dependencies: { "@acme/zones": string };
  readme: string;
  publisher: Trusted | null;
}

const ORIGIN = "https://registry.test";

/** The cookies of a browser. */
class Browser {
  readonly #cookies = new Map<string, string>();
  readonly cookies = {
    get: (name: string): string | undefined => this.#cookies.get(name),
    set: (name: string, value: string): void => {
      this.#cookies.set(name, value);
    },
    delete: (name: string): void => {
      this.#cookies.delete(name);
    },
  };

  header(): string {
    return [...this.#cookies].map(([name, value]) => `${name}=${value}`).join("; ");
  }
}

/** The key that signs in the tests, which is a new one in each process. */
export const KEY = sign.ed25519.generate();

function environment(): HashMap<string, string> {
  return new HashMap([
    ["APP_ADDRESS", ORIGIN],
    ["APP_SIGNING_KEY", base64.encode(Bytes.concat([KEY.secretKey, KEY.publicKey]))],
    ["APP_SECRET", random.token()],
    ["APP_STORAGE_FOLDER", `.rt/test-objects/${random.uuid()}`],
    ["APP_BUILDER_TOOLCHAIN", "1.0.0"],
    ["APP_BUILDER_X64_URL", "http://engine.test"],
    ["APP_BUILDER_ARM64_URL", "http://engine.test"],
  ]);
}

const VARIABLES = environment();

interface Trusted {
  repository: string;
  workflow: string;
}

/** What the archive of a version says. */
export function manifest(
  version = "1.0.0",
  description = "Reads the days",
  publisher: Trusted | null = null,
  readme = "# Dates\n",
): Manifest {
  return {
    name: "@acme/dates",
    version,
    description,
    license: "MIT",
    repository: "https://git.example/acme/dates",
    keywords: ["calendar"],
    rt: ">=1.0",
    dependencies: { "@acme/zones": "^1.2" },
    readme,
    publisher,
  };
}

export class Registry {
  readonly engine: Engine;
  readonly #server: TestServer;
  readonly #mock: MockFetch;

  private constructor(server: TestServer, engine: Engine, mock: MockFetch) {
    this.#server = server;
    this.engine = engine;
    this.#mock = mock;
  }

  static async open(): Promise<Registry> {
    const engine = new Engine();
    const mock = engine.listen();
    return new Registry(await testServer({ database: "docker", env: VARIABLES }), engine, mock);
  }

  async close(): Promise<void> {
    this.#mock.restore();
    await this.#server.close();
  }

  /** Asks for a path of the registry, or for an address of another host that leads to it. */
  async ask(method: string, path: string, init: RequestInit = {}): Promise<Response> {
    return await this.#server.fetch(new URL(path, ORIGIN).href, { ...init, method });
  }

  /** Asks with a JSON body. */
  async send(method: string, path: string, body: object, headers: [string, string][]): Promise<
    Response
  > {
    return await this.ask(method, path, {
      headers: [["content-type", "application/json"], ...headers],
      body: JSON.stringify(body),
    });
  }

  /** Asks with a form. */
  async form(path: string, fields: [string, string][]): Promise<Response> {
    return await this.ask("POST", path, { body: new URLSearchParams(fields) });
  }

  async text(path: string): Promise<string> {
    const answer = await this.ask("GET", path);
    return `${answer.status} ${await answer.text()}`;
  }

  /** Sends an archive to the path of its version. */
  async publish(token: string, given: Manifest, path = `${given.name}/${given.version}`): Promise<
    Response
  > {
    return await this.ask(
      "PUT",
      `/api/v1/packages/${path.replace("@", "")}`,
      {
        headers: [["authorization", `Bearer ${token}`], ["content-type", "application/zstd"]],
        body: archive(given),
      },
    );
  }
}

/** Runs a test with a registry of its own. */
export async function withRegistry(body: (registry: Registry) => Promise<void>): Promise<void> {
  const registry = await Registry.open();
  try {
    await body(registry);
  } finally {
    await registry.close();
  }
}

/** A new account. */
export async function person(email: string, isAdmin = false): Promise<string> {
  const id = random.uuid();
  await sql`
    insert into accounts (id, name, email, is_admin)
    values (${id}::text::uuid, ${email}, ${email}, ${isAdmin})
  `.exec();
  return id;
}

/** An account with a scope of its own and a token for it. */
export async function publisher(scope: string, actions: Action[] = ["publish", "yank"]): Promise<
  { account: string; token: string }
> {
  const account = await person(`${scope}@example.com`);
  await create(scope, account);
  const days: i32 = 1;
  const given = { account, scope, actions, days, label: "test" };
  return { account, token: await transaction((tx) => grant(tx, given)) };
}

/** The header of the session of somebody, with or without their second factor. */
export async function session(account: string, isProved = true): Promise<[string, string]> {
  const browser = new Browser();
  await signIn(browser, account);
  if (isProved) {
    await prove(browser);
  }
  return ["cookie", browser.header()];
}
