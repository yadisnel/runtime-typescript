// The containers where the registry opens the packages of others (061 FR-002, FR-003), through the API of the Docker Engine.
// Nothing of a package runs or is read in the process of the registry.
import { Bytes } from "rt:bytes";
import { random } from "rt:crypto";
import { type HttpClient, httpClient } from "rt:http";
import { i64 } from "rt:num";
import { Duration } from "rt:time";
import { validate } from "rt:validate";

import { settings } from "../config.ts";
import { type Files, filesOf, tarOf } from "../lib/tar.ts";

export type Target = "linux-x64" | "linux-arm64";

export function isTarget(text: string): text is Target {
  return text === "linux-x64" || text === "linux-arm64";
}

/** The commands of the image: `builder/<name>.sh`. */
type Script = "verify" | "build" | "test";

interface Job {
  readonly script: Script;
  /** What the command finds in `/work/in`. */
  readonly files: Files;
  readonly environment: readonly (readonly [string, string])[];
  readonly time: Duration;
}

/** What a container did. */
interface Outcome {
  /** The code of its command; null when its time ended. */
  readonly code: number | null;
  /** What it left in `/work/out`, by the names there. */
  readonly files: Files;
  /** The last lines that it wrote. */
  readonly log: string;
}

const API = "/v1.44";
const GIB = 1_073_741_824;
const MEMORY = 4 * GIB;
const CPUS = 2_000_000_000;
const PIDS = 512;
const INPUT = "/work/in";
const OUTPUT = "/work/out";
const LOG_LINES = 400;
const MAX_LOG = 65_536;
const CREATED = 201;
const NOT_FOUND = 404;
/** The engine closes its answers when they end, and the ones that wait are those of the packages. */
const CALL = Duration.minutes(2);
const LABEL = "dev.rt.registry";

/** The error of an engine that does not do what it is asked, which is no fault of the package. */
class EngineError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "EngineError";
  }
}

const engines = new Map<Target, HttpClient>();

/** The targets that this registry builds. */
export function targets(): Target[] {
  const { x64, arm64 } = settings().builder;
  const all: [Target, string][] = [["linux-x64", x64.url], ["linux-arm64", arm64.url]];
  return all.filter(([, url]) => url !== "").map(([target]) => target);
}

function engineOf(target: Target): HttpClient {
  const { x64, arm64 } = settings().builder;
  const { url, ca, cert, key } = target === "linux-x64" ? x64 : arm64;
  if (url === "") {
    throw new EngineError(`the registry has no engine for ${target}`);
  }
  const known = engines.get(target) ?? httpClient({
      baseUrl: url,
      timeout: CALL,
      // The engine is in the network of the registry, and nobody else says its address.
      allowPrivate: true,
      followRedirects: 0,
      tls: {
        ...(ca === undefined ? {} : { ca }),
        ...(cert === undefined ? {} : { cert }),
        ...(key === undefined ? {} : { key }),
      },
    });
  engines.set(target, known);
  return known;
}

/** Fails when an answer of the engine is not one of those that go well. */
async function checked(answer: Response, what: string): Promise<Response> {
  if (!answer.ok) {
    throw new EngineError(`the engine cannot ${what}: ${answer.status} ${await answer.text()}`);
  }
  return answer;
}

/** The container of a command: no user of the machine, no rights, no network but that of the registry, and limits. */
function description({ script, environment }: Job): object {
  const { image, network } = settings().builder;
  return {
    Image: image,
    Cmd: [`/opt/registry/${script}.sh`],
    User: "10001:10001",
    WorkingDir: "/work",
    Env: environment.map(([name, value]) => `${name}=${value}`),
    Labels: { [LABEL]: script },
    HostConfig: {
      NetworkMode: network,
      CapDrop: ["ALL"],
      SecurityOpt: ["no-new-privileges:true"],
      Memory: MEMORY,
      MemorySwap: MEMORY,
      NanoCpus: CPUS,
      PidsLimit: PIDS,
      Init: true,
      RestartPolicy: { Name: "no" },
      LogConfig: { Type: "json-file", Config: { "max-size": "1m", "max-file": "1" } },
    },
  };
}

/** The text of the log of a container: the engine puts eight bytes before each piece, the last four with its length. */
function logText(log: Bytes): string {
  const parts: Bytes[] = [];
  let at: i64 = 0;
  while (at + 8 <= log.length) {
    let size: i64 = 0;
    for (const byte of log.slice(at + 4, at + 8).toUint8Array()) {
      size = size * 256 + i64(byte);
    }
    const start = at + 8;
    parts.push(log.slice(start, start + size > log.length ? log.length : start + size));
    at = start + size;
  }
  // A NUL is no character of a `text` of PostgreSQL.
  return Bytes.concat(parts).toText().replaceAll("\0", "").slice(-MAX_LOG);
}

/** Waits for the command of a container. Null when its time ends before. */
async function waited(engine: HttpClient, id: string, time: Duration): Promise<number | null> {
  const over = AbortSignal.timeout(time.totalMillis());
  try {
    const answer = await engine.post(
      `${API}/containers/${id}/wait`,
      { signal: over, timeout: time.add(CALL) },
    );
    const text = await (await checked(answer, "wait for a container")).text();
    return validate<{ StatusCode: number }>(JSON.parse(text)).StatusCode;
  } catch (error) {
    if (over.aborted) {
      return null;
    }
    throw error;
  }
}

/** Runs a command of the image with some files, and takes its container away whatever happens. */
export async function run(target: Target, job: Job): Promise<Outcome> {
  const engine = engineOf(target);
  const name = `rt-registry-${random.uuid()}`;
  const made = await engine.post(
    `${API}/containers/create`,
    { query: new URLSearchParams({ name }), json: description(job) },
  );
  if (made.status !== CREATED) {
    await checked(made, "make a container");
  }
  try {
    const folder = new URLSearchParams({ path: INPUT });
    const put = await engine.put(
      `${API}/containers/${name}/archive`,
      { query: folder, headers: [["content-type", "application/x-tar"]], body: tarOf(job.files) },
    );
    await checked(put, "take the files of a container");
    await checked(await engine.post(`${API}/containers/${name}/start`), "start a container");
    const code = await waited(engine, name, job.time);
    const lines = new URLSearchParams({ stdout: "1", stderr: "1", tail: String(LOG_LINES) });
    const log = await checked(
      await engine.get(`${API}/containers/${name}/logs`, { query: lines }),
      "give the log of a container",
    );
    return {
      code,
      files: code === null ? new Map() : await left(engine, name),
      log: logText(Bytes.from(await log.bytes())),
    };
  } finally {
    await removed(engine, name);
  }
}

/** The files that a container left. */
async function left(engine: HttpClient, name: string): Promise<Files> {
  const query = new URLSearchParams({ path: OUTPUT });
  const answer = await checked(
    await engine.get(`${API}/containers/${name}/archive`, { query }),
    "give the files of a container",
  );
  const files = filesOf(Bytes.from(await answer.bytes()));
  // The paths of the engine start with the name of the folder.
  return new Map([...files].map(([path, bytes]) => [path.slice(path.indexOf("/") + 1), bytes]));
}

async function removed(engine: HttpClient, name: string): Promise<void> {
  const query = new URLSearchParams({ force: "1", v: "1" });
  const answer = await engine.delete(`${API}/containers/${name}`, { query });
  if (answer.status !== NOT_FOUND) {
    await checked(answer, "take a container away");
  }
}
