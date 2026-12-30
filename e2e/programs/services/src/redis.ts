// `rt:redis` against Redis and Valkey (037 FR-002).
import { Bytes } from "rt:bytes";
import { type Redis, redis, RedisError, type RespValue } from "rt:redis";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

import { counted } from "./counted.ts";

/** Runs `check` with a client of the server at `url`, whose database is empty. */
export async function on(url: string, check: (db: Redis) => Promise<string[]>): Promise<string[]> {
  await using db = redis.connect(url);
  await db.command(["FLUSHALL"]);
  return await check(db);
}

function shown(value: RespValue): string {
  if (Array.isArray(value)) {
    return `[${value.map(shown).join(" ")}]`;
  }
  if (value instanceof RedisError) {
    return value.code;
  }
  return value instanceof Bytes ? `<${value.toHex()}>` : String(value);
}

async function failure(run: () => Promise<unknown>): Promise<string> {
  try {
    await run();
    return "no error";
  } catch (error) {
    return error instanceof RedisError
      ? `${error.code} ${error.message.split(" ")[0]}`
      : String(error);
  }
}

export async function strings(db: Redis): Promise<string[]> {
  const lines = [await db.ping()];
  lines.push(
    `${await db.set("a", "ñ\\r\\n")} ${JSON.stringify(await db.get("a"))} ${await db.get("none")}`,
  );
  await db.set("raw", Bytes.from([0, 13, 10, 255]));
  lines.push((await db.getBytes("raw"))?.toHex() ?? "nothing");
  lines.push(`${await db.set("a", "x", { nx: true })} ${await db.set("b", "x", { xx: true })}`);
  lines.push(`${await db.set("a", "new", { get: true })} ${await db.get("a")}`);
  await db.set("t", "1", { ex: Duration.minutes(1) });
  const isAlive = async (key: string): Promise<boolean> =>
    ((await db.ttl(key))?.totalSeconds() ?? 0) > 50;
  await db.set("t", "2", { keepTtl: true });
  lines.push(
    `${await isAlive("t")} ${await db.ttl("a")} ${await db.expire("a", Duration.minutes(1))}`,
  );
  lines.push(`${await isAlive("a")} ${await db.expire("none", Duration.minutes(1))}`);
  await db.set("short", "1", { ex: Duration.millis(20) });
  await sleep(Duration.millis(60));
  lines.push(`${await db.get("short")}`);
  lines.push(
    `${await db.incr("n")} ${await db.incrBy("n", 9007199254740993)} ${await db.decr("n")}`,
  );
  await db.mset([["x", "1"], ["y", "2"]]);
  lines.push(
    (await db.mget("x", "none", "y")).join(","),
    `${await db.exists("x", "y", "z")} ${await db.del("x", "z")}`,
  );
  const large = "é".repeat(1_000_000);
  await db.set("large", large);
  lines.push(String(await db.get("large") === large));
  return lines;
}

export async function collections(db: Redis): Promise<string[]> {
  const lines: string[] = [];
  lines.push(
    `${await db.hset("h", [["one", "1"], ["two", "2"]])} ${await db.hget("h", "two")} ${await db.hget("h", "x")}`,
  );
  lines.push(
    `${await db.hincrBy("h", "one", 4)} ${await db.hdel("h", "two", "x")} ${[...await db.hgetall("h")].join(";")}`,
  );
  lines.push(`${await db.rpush("l", "b", "c")} ${await db.lpush("l", "a")} ${await db.llen("l")}`);
  lines.push(
    (await db.lrange("l", 0, -1)).join(""),
    `${await db.lpop("l")}${await db.rpop("l")} ${await db.lpop("none")}`,
  );
  lines.push(
    `${await db.blpop(["none", "l"], Duration.seconds(1))} ${await db.blpop(["l"], Duration.millis(30))}`,
  );
  const waited = db.blpop(["later"], Duration.seconds(5));
  // The command that waits has a connection of its own.
  await db.rpush("later", "came");
  lines.push(String(await waited));
  lines.push(
    `${await db.sadd("s", "a", "b", "a")} ${await db.srem("s", "b", "c")} ${await db.smembers("s")}`,
  );
  lines.push(`${await db.sismember("s", "a")} ${await db.sismember("s", "b")}`);
  lines.push(
    `${await db.zadd("z", [[1.5, "low"], [3, "high"], [2, "mid"]])} ${await db.zrange("z", 0, -1)}`,
  );
  lines.push(JSON.stringify(await db.zrange("z", 0, 1, { withScores: true, rev: true })));
  lines.push(
    `${await db.zrange("z", 2, 3, { byScore: true })} ${await db.zscore("z", "low")} ${await db.zscore("z", "x")}`,
  );
  lines.push(`${await db.zincrBy("z", 0.25, "low")} ${await db.zrem("z", "low", "x")}`);
  const keys = Array.from({ length: 300 }, (_, at) => `many:${at}`);
  await Promise.all(keys.map((key) => db.set(key, "1")));
  const found = new Set<string>();
  for await (const key of db.scan({ match: "many:*", count: 50, type: "string" })) {
    found.add(key);
  }
  lines.push(`scanned ${found.size}`);
  return lines;
}

export async function streams(db: Redis): Promise<string[]> {
  const lines: string[] = [];
  const first = await db.xadd("log", "1-1", [["a", "1"], ["b", "2"]]);
  await db.xadd("log", "2-1", [["a", "3"]], { maxLen: 10 });
  lines.push(first, JSON.stringify(await db.xread([["log", "0"]], { count: 1 })));
  lines.push(JSON.stringify(await db.xread([["log", "2-1"]], { block: Duration.millis(30) })));
  await db.command(["XGROUP", "CREATE", "log", "team", "0"]);
  lines.push(JSON.stringify(await db.xreadgroup("team", "ana", [["log", ">"]])));
  lines.push(
    `${await db.xack("log", "team", "1-1", "9-9")} ${JSON.stringify(await db.xreadgroup("team", "ana", [["log", "0"]]))}`,
  );
  return lines;
}

export async function together(db: Redis): Promise<string[]> {
  const lines: string[] = [];
  lines.push(shown(await db.eval("return {KEYS[1], ARGV[1], 7, false}", ["k"], ["v"])));
  const add = db.script("return redis.call(\x27INCRBY\x27, KEYS[1], ARGV[1])");
  lines.push(`${shown(await add.run(["n"], ["2"]))} ${shown(await add.run(["n"], ["3"]))}`);
  await db.command(["SCRIPT", "FLUSH"]);
  lines.push(shown(await add.run(["n"], ["4"])));
  const replies = await db.pipeline().set("p", "1").incr("p").lpush("p", "x").get("p").exec();
  lines.push(shown(replies));
  lines.push(shown(await db.multi().set("m", "1").incr("m").exec()));

  const held = await db.watch("m");
  const read = await held.get("m");
  await db.set("m", "9");
  lines.push(`${read} ${shown(await held.multi().set("m", "lost").exec())} ${await db.get("m")}`);
  await held.close();
  const again = await db.watch("m");
  lines.push(`${shown(await again.multi().incr("m").exec())} ${await db.get("m")}`);
  await again.close();
  const all = await Promise.all(Array.from({ length: 1000 }, () => db.incr("count")));
  lines.push(`${all.length} ${Math.max(...all.map(Number))}`);
  return lines;
}

/** Waits until the server has `count` subscriptions to `channel`. */
async function heard(db: Redis, command: (string | Bytes | i64)[], count: string): Promise<void> {
  while (!shown(await db.command(command)).includes(count)) {
    await sleep(Duration.millis(5));
  }
}

export async function published(db: Redis): Promise<string[]> {
  const lines: string[] = [];
  const own = (async (): Promise<void> => {
    let count = 0;
    for await (const { channel, message } of db.subscribe("news", "other")) {
      lines.push(`${channel}: ${message}`);
      count += 1;
      if (count === 2) {
        break;
      }
    }
  })();
  await heard(db, ["PUBSUB", "NUMSUB", "news", "other"], "other 1");
  lines.push(`to ${await db.publish("news", "one")}`);
  await db.publish("other", "ñ");
  await own;
  await heard(db, ["PUBSUB", "NUMSUB", "news", "other"], "other 0");
  const patterns = (async (): Promise<void> => {
    for await (const { channel, pattern, message } of db.psubscribe("n*")) {
      lines.push(`${pattern} ${channel}: ${message}`);
      break;
    }
  })();
  await heard(db, ["PUBSUB", "NUMPAT"], "1");
  await db.publish("news", "two");
  await patterns;
  return lines;
}

export async function errors(db: Redis): Promise<string[]> {
  const lines: string[] = [];
  await db.set("text", "x");
  lines.push(await failure(() => db.incr("text")), await failure(() => db.lpush("text", "y")));
  lines.push(
    await failure(() => db.command(["NOSUCH"])),
    await failure(() => db.eval("return x.y", [], [])),
  );
  lines.push(await failure(() => db.command(["SUBSCRIBE", "a"])));
  lines.push(String(await db.get("text")));
  // The server cuts every other connection, and the client opens others.
  await db.command(["CLIENT", "KILL", "TYPE", "normal", "SKIPME", "yes"]);
  await sleep(Duration.millis(50));
  lines.push(String(await db.get("text")));
  return lines;
}

/** The keys that the server lets a user in with. */
export async function users(url: string, db: Redis): Promise<string[]> {
  await db.command([
    "ACL",
    "SETUSER",
    "reader",
    "on",
    ">secret",
    "~r:*",
    "+get",
    "+hello",
    "+select",
    "+client",
  ]);
  await db.set("r:1", "yes");
  const host = url.slice("redis://".length);
  await using reader = redis.connect(`redis://reader:secret@${host}`);
  await using other = redis.connect(url, { username: "reader", password: "wrong" });
  const lines = [`${await reader.get("r:1")} ${await failure(() => reader.get("a"))}`];
  lines.push(await failure(() => reader.set("r:1", "no")), await failure(() => other.get("r:1")));
  await using second = redis.connect(`${url}/1`);
  await second.set("only", "1");
  lines.push(`${await second.get("only")} ${await db.get("only")}`);
  return lines;
}

export async function figures(db: Redis): Promise<string[]> {
  const series = [
    `rt_redis_commands_total{command="INCR"}`,
    `rt_redis_command_duration_seconds_count{command="INCR"}`,
    `rt_redis_commands_total{command="LPUSH"}`,
    `rt_redis_errors_total{command="LPUSH"}`,
  ];
  return await counted(series, async () => {
    await Promise.all([db.incr("figure"), db.incr("figure"), db.incr("figure")]);
    await failure(() => db.lpush("figure", "x"));
  });
}
