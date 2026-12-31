// The options that a server of the code refuses before it listens.
import { route, router, serve, type ServeOptions } from "rt:http";
import { Duration } from "rt:time";

const app = router([route("/", { GET: () => new Response("home") })]);

function refused(options: ServeOptions): string {
  try {
    serve(app, options);
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}: ${error.message}` : "no error";
  }
  return "it started";
}

export function run(): string {
  const all = [
    refused({ port: 70_000 }),
    refused({ port: -1 }),
    refused({ limits: { body: 0 } }),
    refused({ limits: { headerCount: -3 } }),
    refused({ limits: { idleTimeout: Duration.ZERO } }),
    refused({ hostname: "example.com" }),
    refused({ trustProxy: ["10.0.0.0/8", "10.0.0.0/33"] }),
  ];
  return all.join("\n");
}
