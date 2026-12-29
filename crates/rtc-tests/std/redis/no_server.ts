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

console.log(await failure(open("http://localhost")));
console.log(await failure(open("redis://localhost/first")));
console.log(await failure(async () => redis.connect("redis://localhost", { poolSize: 0 })));

// Nobody listens on the port 1.
const client = redis.connect("redis://127.0.0.1:1");
console.log(await failure(() => client.get("a")));
console.log(await failure(() => client.pipeline().get("a").incr("b").exec().then(([first]) => {
  throw first instanceof RedisError ? first : new Error("a reply");
})));
console.log(await failure(() => client.command(["SELECT", 1])));
console.log(await failure(() => client.set("a", "1", { nx: true, xx: true, ex: Duration.seconds(1) })));
console.log((await client.pipeline().exec()).length);
await client.close();
console.log(await failure(() => client.ping()));
