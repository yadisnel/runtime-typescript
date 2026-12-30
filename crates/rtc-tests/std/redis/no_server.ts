// What `rt:redis` says without a server: wrong options, a refused connection and a client that is closed.
import { redis, RedisError } from "rt:redis";
import { Duration } from "rt:time";

async function failure(work: () => Promise<unknown>): Promise<string> {
  try {
    await work();
    return "nothing";
  } catch (error) {
    return error instanceof RedisError ? `${error.name} ${error.code}: ${error.message}` : "another error";
  }
}

function open(url: string): () => Promise<unknown> {
  return async () => redis.connect(url);
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  lines.push(await failure(open("http://localhost")));
  lines.push(await failure(open("redis://localhost/first")));
  lines.push(await failure(async () => redis.connect("redis://localhost", { poolSize: 0 })));

  // Nobody listens on the port 1.
  const client = redis.connect("redis://127.0.0.1:1");
  lines.push(await failure(() => client.get("a")));
  lines.push(await failure(() => client.pipeline().get("a").incr("b").exec().then(([first]) => {
    throw first instanceof RedisError ? first : new Error("a reply");
  })));
  lines.push(await failure(() => client.command(["SELECT", 1])));
  lines.push(await failure(() => client.set("a", "1", { nx: true, xx: true, ex: Duration.seconds(1) })));
  lines.push((await client.pipeline().exec()).length.toString());
  await client.close();
  lines.push(await failure(() => client.ping()));
  return lines.join("\n");
}
