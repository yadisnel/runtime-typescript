// The handler of examples/hello on the HTTP server of Node, with one process for each core.
import cluster from "node:cluster";
import { createServer } from "node:http";

const cores = Number(process.env.CORES);
const port = Number(process.env.PORT);

function answer(response, status, type, body) {
  response.writeHead(status, { "content-type": type, "content-length": Buffer.byteLength(body) });
  response.end(body);
}

if (cluster.isPrimary) {
  for (let core = 0; core < cores; core += 1) {
    cluster.fork();
  }
  process.on("SIGTERM", () => process.exit(0));
} else {
  createServer((request, response) => {
    const { pathname } = new URL(request.url, "http://localhost");
    if (pathname === "/") {
      answer(response, 200, "text/plain;charset=UTF-8", "Hello, world!");
    } else if (pathname === "/json") {
      answer(response, 200, "application/json", JSON.stringify({ message: "Hello, world!" }));
    } else {
      answer(response, 404, "text/plain;charset=UTF-8", "Not found");
    }
  }).listen(port);
}
