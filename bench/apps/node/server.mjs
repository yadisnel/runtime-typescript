// The application of examples/techempower on the HTTP server of Node, with one process for each core.
import cluster from "node:cluster";
import { createServer } from "node:http";
import pg from "pg";

const CORES = Number(process.env.CORES);
const PORT = Number(process.env.PORT);
const CONNECTIONS = 10;
const ROWS = 10_000;
const MOST = 500;
const TEXT = "text/plain; charset=utf-8";
const JSON_TYPE = "application/json";
const HTML = "text/html; charset=utf-8";
const ESCAPED = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };

const pool = new pg.Pool({ connectionString: process.env.DATABASE_URL, max: CONNECTIONS });

function chance() {
  return Math.floor(Math.random() * ROWS) + 1;
}

function countOf(asked) {
  const count = asked !== null && /^[0-9]{1,9}$/.test(asked) ? Number(asked) : 1;
  return Math.min(Math.max(count, 1), MOST);
}

async function world() {
  const text = 'select id, randomnumber as "randomNumber" from world where id = $1';
  const { rows: [row] } = await pool.query({ name: "world", text, values: [chance()] });
  return row;
}

function worlds(count) {
  return Promise.all(Array.from({ length: count }, world));
}

async function save(rows) {
  const sorted = rows.toSorted((a, b) => a.id - b.id);
  const client = await pool.connect();
  try {
    await client.query("begin");
    for (const { id, randomNumber } of sorted) {
      const text = "update world set randomnumber = $1 where id = $2";
      await client.query({ name: "save", text, values: [randomNumber, id] });
    }
    await client.query("commit");
  } catch (error) {
    await client.query("rollback");
    throw error;
  } finally {
    client.release();
  }
}

async function updates(count) {
  const changed = (await worlds(count)).map(({ id }) => ({ id, randomNumber: chance() }));
  await save(changed);
  return changed;
}

async function fortunes() {
  const { rows } = await pool.query({ name: "fortunes", text: "select id, message from fortune" });
  const sorted = [...rows, { id: 0, message: "Additional fortune added at request time." }]
    .sort((a, b) => (a.message < b.message ? -1 : 1));
  const lines = sorted.map(({ id, message }) =>
    `<tr><td>${id}</td><td>${message.replace(/[&<>"']/g, (found) => ESCAPED[found])}</td></tr>`
  );
  return "<!DOCTYPE html><html><head><title>Fortunes</title></head><body><table><tr><th>id</th><th>message</th></tr>" +
    `${lines.join("")}</table></body></html>`;
}

async function answer(url) {
  const queries = () => countOf(url.searchParams.get("queries"));
  switch (url.pathname) {
    case "/plaintext":
      return [TEXT, "Hello, World!"];
    case "/json":
      return [JSON_TYPE, JSON.stringify({ message: "Hello, World!" })];
    case "/db":
      return [JSON_TYPE, JSON.stringify(await world())];
    case "/queries":
      return [JSON_TYPE, JSON.stringify(await worlds(queries()))];
    case "/updates":
      return [JSON_TYPE, JSON.stringify(await updates(queries()))];
    case "/fortunes":
      return [HTML, await fortunes()];
    default:
      return undefined;
  }
}

function send(response, status, type, body) {
  response.writeHead(status, { "content-type": type, "content-length": Buffer.byteLength(body) });
  response.end(body);
}

if (cluster.isPrimary) {
  for (let core = 0; core < CORES; core += 1) {
    cluster.fork();
  }
  process.on("SIGTERM", () => process.exit(0));
} else {
  createServer(async (request, response) => {
    try {
      const found = await answer(new URL(request.url, "http://localhost"));
      send(response, found === undefined ? 404 : 200, ...(found ?? [TEXT, "Not Found"]));
    } catch (error) {
      console.error(error);
      send(response, 500, TEXT, "Internal Server Error");
    }
  }).listen(PORT);
}
