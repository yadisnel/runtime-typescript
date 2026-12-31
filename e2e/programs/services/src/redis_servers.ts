// `rt:redis` with a cluster and with a Sentinel, while a slot moves and while the master changes.
import { Bytes } from "rt:bytes";
import { type Redis, redis, type RespValue } from "rt:redis";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

/** The slot of `foo`, which the third master has at the start. */
const SLOT = "12182";
const PORTS = ["7001", "7002", "7003"];

function replyText(reply: RespValue): string {
  return reply instanceof Bytes ? reply.toText() : String(reply);
}

async function textOf(node: Redis, ...command: string[]): Promise<string> {
  return replyText(await node.command(command));
}

/** Tells every master that the one with the name `id` has the slot. */
async function give(nodes: Redis[], id: string): Promise<void> {
  await Promise.all(nodes.map((node) => textOf(node, "CLUSTER", "SETSLOT", SLOT, "NODE", id)));
}

export async function cluster(host: string): Promise<string[]> {
  const lines: string[] = [];
  await using db = redis.connect(`redis://${host}:7002`, { cluster: true });
  const nodes = PORTS.map((port) => redis.connect(`redis://${host}:${port}`));
  const [first, , third] = nodes;
  if (first === undefined || third === undefined) {
    return ["no nodes"];
  }
  const keys = Array.from({ length: 200 }, (_, at) => `key:${at}`);
  await Promise.all(keys.map((key) => db.set(key, key)));
  const read = await Promise.all(keys.map((key) => db.get(key)));
  lines.push(String(read.every((value, at) => value === keys[at])));
  const sizes = await Promise.all(nodes.map((node) => textOf(node, "DBSIZE")));
  lines.push(String(sizes.every((size) => Number(size) > 20)));
  lines.push(
    `${await db.mset([["{t}a", "1"], ["{t}b", "2"]])} ${(await db.mget("{t}a", "{t}b")).join("")}`,
  );

  await db.set("foo", "1");
  const [target, source] = [
    await textOf(first, "CLUSTER", "MYID"),
    await textOf(third, "CLUSTER", "MYID"),
  ];
  await textOf(first, "CLUSTER", "SETSLOT", SLOT, "IMPORTING", source);
  await textOf(third, "CLUSTER", "SETSLOT", SLOT, "MIGRATING", target);
  // The slot is in the middle of its move: what is not in the old node is in the new one.
  lines.push(`${await db.get("foo")} ${await db.set("{foo}new", "2")} ${await db.get("{foo}new")}`);
  await textOf(third, "MIGRATE", "127.0.0.1", "7001", "foo", "0", "5000");
  lines.push(`${await db.get("foo")} ${shown(await db.multi().incr("foo").get("foo").exec())}`);
  await give(nodes, target);
  lines.push(`${await db.get("foo")} ${await db.get("{foo}new")}`);
  const held = await db.watch("foo");
  lines.push(shown(await held.multi().incr("foo").exec()));
  await held.close();

  await db.del("foo", "{foo}new");
  await give(nodes, source);
  lines.push(`${await db.set("foo", "back")} ${await textOf(third, "GET", "foo")}`);
  await Promise.all(nodes.map((node) => textOf(node, "FLUSHALL")));
  await Promise.all(nodes.map((node) => node.close()));
  return lines;
}

function shown(replies: RespValue[] | null): string {
  return replies === null ? "nothing" : replies.map(String).join(",");
}

export async function sentinel(host: string): Promise<string[]> {
  const lines: string[] = [];
  await using watcher = redis.connect(`redis://${host}:26379`);
  await using db = redis.connect("redis://", {
    password: "secret",
    sentinel: { master: "main", nodes: ["127.0.0.1:1", `${host}:26379`] },
  });
  lines.push(`${await db.set("a", "0")} ${await db.get("a")}`);
  const master = async (): Promise<string> =>
    shownList(await watcher.command(["SENTINEL", "GET-MASTER-ADDR-BY-NAME", "main"]));
  const old = await master();
  lines.push(await textOf(watcher, "SENTINEL", "FAILOVER", "main"));
  let count = 0;
  while (await master() === old) {
    await db.incr("count");
    count += 1;
    await sleep(Duration.millis(20));
  }
  // The old master is a replica now, or it will be: the writes go to the new one.
  const written = await db.set("b", "after");
  lines.push(`${count > 0} ${written} ${await db.get("b")} ${await db.get("a")}`);
  return lines;
}

function shownList(reply: RespValue): string {
  return Array.isArray(reply) ? reply.map(replyText).join(":") : replyText(reply);
}
