// The reads of a key of the Redis at REDIS in a second, 800 at a time, and the milliseconds that the file LARGE takes to go to
// the S3 server at STORAGE. `bench/services.sh` measures the same with `redis-benchmark` and with `aws s3 cp`. Then the
// milliseconds of 1,000 emails to the server at MAIL, and those of a message until two more processes have it through the
// server at NATS. Those two are this program with PEER.
import { env } from "rt:config";
import { channel } from "rt:core";
import { open, stat } from "rt:fs";
import { mail } from "rt:mail";
import { nats } from "rt:nats";
import { redis } from "rt:redis";
import { storage } from "rt:storage";
import { Duration, Timestamp } from "rt:time";
import { sleep } from "rt:timer";

const ROUNDS = 5;
/** The 50 connections of `redis-benchmark` with 16 commands on their way in each one. */
const READERS = 800;
const READS = 1_000_000;
const MILLISECONDS = 1_000;
const KEY = "key";
const EMAILS = 1_000;
const MESSAGES = 1_000;
/** The other processes that get each message. */
const PEERS = 2;
const NANOSECONDS = 1_000_000;

/** A message, with the milliseconds of the clock when it went: every process of a machine has the same one. */
interface News {
  place: number;
  sent: number;
}

/** That a process got a message, and the milliseconds that it took. */
interface Arrival {
  place: number;
  taken: number;
}

/** The milliseconds of the clock, with their part. */
function now(): number {
  return Number(Timestamp.now().epochNanos) / NANOSECONDS;
}

const connection = await nats.connect(env.require("NATS"));
const news = channel<News>("news", { backend: nats.channels<News>(connection) });
const arrivals = channel<Arrival>("arrivals", { backend: nats.channels<Arrival>(connection) });

if (env.get("PEER") !== undefined) {
  news.subscribe(async ({ place, sent }) => {
    await arrivals.publish({ place, taken: now() - sent });
  });
  // `measure.sh` ends it.
  await sleep(Duration.hours(1));
}

const db = redis.connect(env.require("REDIS"));
const bucket = storage.s3({
  endpoint: env.require("STORAGE"),
  bucket: "files",
  region: "us-east-1",
  accessKeyId: "minio",
  secretAccessKey: "minio-secret",
  forcePathStyle: true,
});
const large = env.require("LARGE");

let left = 0;

async function read(): Promise<void> {
  while (left > 0) {
    left -= 1;
    if (await db.get(KEY) !== "xxx") {
      throw new Error("The key has another value");
    }
  }
}

async function reads(): Promise<number> {
  left = READS;
  const begin = performance.now();
  await Promise.all(Array.from({ length: READERS }, read));
  return READS / (performance.now() - begin) * MILLISECONDS;
}

async function upload(): Promise<number> {
  const { size } = await stat(large);
  await using file = await open(large);
  const begin = performance.now();
  await bucket.put("rt", file.readable(), { size });
  return performance.now() - begin;
}

/** All the emails at a time, through the four connections of the mailer. */
async function emails(): Promise<number> {
  const mailer = mail.smtp({ host: env.require("MAIL"), port: 1025, secure: "none" });
  const begin = performance.now();
  await Promise.all(
    Array.from(
      { length: EMAILS },
      async (_, place) =>
        await mailer.send({
          from: "shop@example.com",
          to: `person-${place}@example.com`,
          subject: `Your order ${place}`,
          text: "It is on its way.",
        }),
    ),
  );
  const taken = performance.now() - begin;
  await mailer.close();
  return taken;
}

/** How many processes have the last message, and how long the slowest one took. */
let arrived = { place: 0, count: 0, taken: 0 };
arrivals.subscribe(({ place, taken }) => {
  if (place === arrived.place) {
    arrived = { place, count: arrived.count + 1, taken: Math.max(arrived.taken, taken) };
  }
});

/** Publishes a message and waits until every process has it, or for a second. */
async function told(place: number): Promise<number | undefined> {
  arrived = { place, count: 0, taken: 0 };
  await news.publish({ place, sent: now() });
  const begin = performance.now();
  while (performance.now() - begin < MILLISECONDS) {
    if (arrived.count === PEERS) {
      return arrived.taken;
    }
    await sleep(Duration.millis(1));
  }
  return undefined;
}

async function broadcasts(): Promise<number> {
  let sum = 0;
  for (let place = 1; place <= MESSAGES; place += 1) {
    const taken = await told(place);
    if (taken === undefined) {
      throw new Error("A process did not get a message");
    }
    sum += taken;
  }
  return sum / MESSAGES;
}

await db.set(KEY, "xxx");
const get: number[] = [];
while (get.length < ROUNDS) {
  get.push(await reads());
}
const uploads: number[] = [];
while (uploads.length < ROUNDS) {
  uploads.push(await upload());
}
await db.close();
const mails: number[] = [];
while (mails.length < ROUNDS) {
  mails.push(await emails());
}
// The other processes may still be starting.
for (let place = -1; await told(place) === undefined; place -= 1) {
  console.error("The other processes are not there yet");
}
const broadcast: number[] = [];
while (broadcast.length < ROUNDS) {
  broadcast.push(await broadcasts());
}
await connection.close();
console.log(JSON.stringify({ get, upload: uploads, mails, broadcast }));
