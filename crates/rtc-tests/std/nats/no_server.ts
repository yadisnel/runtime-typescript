// What `rt:nats` says without a server: wrong options and a refused connection.
import { nats, NatsError } from "rt:nats";

async function failure(work: () => Promise<unknown>): Promise<string> {
  try {
    await work();
    return "nothing";
  } catch (error) {
    return error instanceof NatsError ? `${error.name} ${error.code}: ${error.message}` : "another error";
  }
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  lines.push(await failure(() => nats.connect("http://localhost")));
  lines.push(await failure(() => nats.connect([])));
  lines.push(await failure(() => nats.connect("127.0.0.1", { token: "a", creds: "b" })));
  // Nobody listens on the port 1.
  lines.push(await failure(() => nats.connect("nats://127.0.0.1:1")));
  return lines.join("\n");
}
