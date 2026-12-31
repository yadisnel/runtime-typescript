// The application of examples/techempower on the server and the PostgreSQL client of Bun, with a process for each core.
import { SQL } from "bun";

interface World {
  id: number;
  randomNumber: number;
}

interface Fortune {
  id: number;
  message: string;
}

const CORES = Number(process.env.CORES);
const PORT = Number(process.env.PORT);
const CONNECTIONS = 10;
const ROWS = 10_000;
const MOST = 500;
const ADDED: Fortune = { id: 0, message: "Additional fortune added at request time." };

function chance(): number {
  return Math.floor(Math.random() * ROWS) + 1;
}

function countOf(asked: string | null): number {
  const count = asked !== null && /^[0-9]{1,9}$/.test(asked) ? Number(asked) : 1;
  return Math.min(Math.max(count, 1), MOST);
}

function serve(): void {
  const sql = new SQL(process.env.DATABASE_URL ?? "", { max: CONNECTIONS });

  async function world(): Promise<World> {
    const [row] = await sql`select id, randomnumber as "randomNumber" from world where id = ${chance()}`;
    return row;
  }

  function worlds(request: Request): Promise<World[]> {
    const count = countOf(new URL(request.url).searchParams.get("queries"));
    return Promise.all(Array.from({ length: count }, world));
  }

  async function updates(request: Request): Promise<World[]> {
    const changed = (await worlds(request)).map(({ id }) => ({ id, randomNumber: chance() }));
    const sorted = changed.toSorted((a, b) => a.id - b.id);
    await sql.begin(async (tx) => {
      for (const { id, randomNumber } of sorted) {
        await tx`update world set randomnumber = ${randomNumber} where id = ${id}`;
      }
    });
    return changed;
  }

  async function fortunes(): Promise<Response> {
    const rows: Fortune[] = await sql`select id, message from fortune`;
    const sorted = [...rows, ADDED].sort((a, b) => a.message < b.message ? -1 : 1);
    const lines = sorted.map(
      ({ id, message }) => `<tr><td>${id}</td><td>${Bun.escapeHTML(message)}</td></tr>`,
    );
    const page =
      "<!DOCTYPE html><html><head><title>Fortunes</title></head><body><table><tr><th>id</th><th>message</th></tr>" +
      `${lines.join("")}</table></body></html>`;
    return new Response(page, { headers: { "content-type": "text/html; charset=utf-8" } });
  }

  Bun.serve({
    port: PORT,
    reusePort: true,
    development: false,
    routes: {
      "/plaintext": () => new Response("Hello, World!"),
      "/json": () => Response.json({ message: "Hello, World!" }),
      "/db": async () => Response.json(await world()),
      "/queries": async (request) => Response.json(await worlds(request)),
      "/updates": async (request) => Response.json(await updates(request)),
      "/fortunes": fortunes,
    },
    fetch: () => new Response("Not Found", { status: 404 }),
  });
}

if (process.env.BENCH_WORKER === "1") {
  serve();
} else {
  const env = { ...process.env, BENCH_WORKER: "1" };
  const stdio: ["ignore", "inherit", "inherit"] = ["ignore", "inherit", "inherit"];
  const cmd = [process.execPath, import.meta.path];
  const workers = Array.from({ length: CORES }, () => Bun.spawn({ cmd, env, stdio }));
  process.on("SIGTERM", async () => {
    workers.forEach((worker) => worker.kill());
    await Promise.all(workers.map((worker) => worker.exited));
    process.exit(0);
  });
}
