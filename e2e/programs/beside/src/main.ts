// An application with other servers beside it, which a hook of the start opens with a certificate of two files.
import { readText } from "rt:fs";
import { type Ctx, onStart, route, router, serve } from "rt:http";
import { tls } from "rt:net";

const HOST = "127.0.0.1";

function says(name: string): { fetch: (req: Request, ctx: Ctx) => Response } {
  return { fetch: (_, ctx) => new Response(`${name} ${ctx.url.protocol} ${ctx.ip}`) };
}

let ports: i32[] = [];

onStart(async () => {
  const cert = await readText("cert.pem");
  const key = await readText("key.pem");
  const config = tls.serverConfig({ cert, key });
  const servers = [
    serve(says("both"), { port: 0, hostname: HOST, tls: config }),
    serve(says("old"), { port: 0, hostname: HOST, tls: config, http2: false }),
    serve(says("plain"), { port: 0, hostname: HOST, http2: "h2c", trustProxy: ["127.0.0.0/8"] }),
  ];
  ports = servers.map(({ port }) => port);
});

export default router([route("/", { GET: (ctx) => ctx.text(ports.join(" ")) })]);
