// A Docker Engine that has no containers. It answers as the real one, and does what `builder/` would do with an archive which
// is only the JSON that `rt unpack` prints. The real image is tried by `tests/local/run.sh`.
import { Bytes } from "rt:bytes";
import { HashMap } from "rt:collections";
import { type MockFetch, mockFetch } from "rt:test";
import { validate } from "rt:validate";

import { type Files, filesOf, tarOf } from "../../src/lib/tar.ts";

const ENGINE = "http://engine.test";
const EMAILS_URL = "https://api.github.com/user/emails";
export const JWKS_URL = "https://token.actions.githubusercontent.com/.well-known/jwks";

/** What a container is made of, as far as the tests look at it. */
export interface Description {
  readonly script: string;
  readonly environment: readonly string[];
  readonly json: string;
}

interface Container {
  readonly description: Description;
  input: Files;
  code: number;
  output: ReadonlyMap<string, Bytes>;
}

/** The archive of a package whose manifest says this. */
export function archive(manifest: object): Uint8Array<ArrayBuffer> {
  return new TextEncoder().encode(JSON.stringify(manifest));
}

function logOf(text: string): Uint8Array<ArrayBuffer> {
  const bytes = new TextEncoder().encode(text);
  const out = new Uint8Array(8 + bytes.length);
  out.set([1, 0, 0, 0, 0, 0, Math.floor(bytes.length / 256), bytes.length % 256], 0);
  out.set(bytes, 8);
  return out;
}

export class Engine {
  readonly made: Description[] = [];
  readonly removed: string[] = [];
  /** How the next containers of `build.sh` end. */
  buildCode = 0;
  /** How the next containers of `test.sh` end. */
  testCode = 0;
  /** What the server of GitHub answers for its keys. */
  jwks = '{"keys":[]}';
  /** The addresses that it says a person has. */
  emails = "[]";
  readonly #containers = new Map<string, Container>();

  /** Answers the requests of the registry until the test ends. */
  listen(): MockFetch {
    const routes = new HashMap<string, (req: Request) => Promise<Response>>();
    routes.set(`${ENGINE}/*`, (req) => this.#answer(req));
    routes.set(JWKS_URL, async () => new Response(this.jwks));
    routes.set(EMAILS_URL, async () => new Response(this.emails));
    return mockFetch(routes);
  }

  async #answer(req: Request): Promise<Response> {
    const url = new URL(req.url);
    const [, , , id = "", action = ""] = url.pathname.split("/");
    if (id === "create") {
      return this.#create(url.searchParams.get("name") ?? "", await req.text());
    }
    const container = this.#containers.get(id);
    if (container === undefined) {
      return new Response("no container", { status: 404 });
    }
    if (req.method === "DELETE") {
      this.#containers.delete(id);
      this.removed.push(id);
      return new Response(null, { status: 204 });
    }
    if (action === "archive" && req.method === "PUT") {
      container.input = filesOf(Bytes.from(await req.bytes()));
      return new Response(null, { status: 200 });
    }
    if (action === "archive") {
      const files = [...container.output].map(([name, bytes]): [string, Bytes] => [
        `out/${name}`,
        bytes,
      ]);
      return new Response(tarOf(new Map(files)).toUint8Array());
    }
    if (action === "start") {
      this.#run(container);
      return new Response(null, { status: 204 });
    }
    return action === "wait"
      ? new Response(JSON.stringify({ StatusCode: container.code }))
      : new Response(logOf(`${container.description.script} ended\n`));
  }

  #create(name: string, json: string): Response {
    const script = /registry\/(\w+)\.sh/.exec(json)?.[1] ?? "";
    const { Env: environment } = validate<{ Env: string[] }>(JSON.parse(json));
    const description = { script, environment, json };
    this.made.push(description);
    this.#containers.set(name, { description, input: new Map(), code: 0, output: new Map() });
    return new Response(JSON.stringify({ Id: name }), { status: 201 });
  }

  #run(container: Container): void {
    const given = container.input.get("package.tar.zst") ?? Bytes.empty();
    const { script } = container.description;
    if (script === "test") {
      container.code = this.testCode;
    } else if (script === "build") {
      container.code = this.buildCode;
      const names = ["ir.tar.zst", "doc.json", "llms.txt", "llms-full.txt"];
      container.output = new Map(
        names.map((name) => [name, Bytes.from(`${name} of ${given.toText()}`)]),
      );
    } else {
      const isPackage = given.toText().startsWith("{");
      container.output = isPackage
        ? new Map([["manifest.json", given]])
        : new Map([["problem.txt", Bytes.from("the package has a wrong archive\n")]]);
    }
  }
}
