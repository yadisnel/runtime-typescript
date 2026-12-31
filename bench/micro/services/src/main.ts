// The reads of a key of the Redis at REDIS in a second, 800 at a time, and the milliseconds that the file LARGE takes to go to
// the S3 server at STORAGE. `bench/services.sh` measures the same with `redis-benchmark` and with `aws s3 cp`.
import { env } from "rt:config";
import { open, stat } from "rt:fs";
import { redis } from "rt:redis";
import { storage } from "rt:storage";

const ROUNDS = 5;
/** The 50 connections of `redis-benchmark` with 16 commands on their way in each one. */
const READERS = 800;
const READS = 1_000_000;
const MILLISECONDS = 1_000;
const KEY = "key";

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
console.log(JSON.stringify({ get, upload: uploads }));
