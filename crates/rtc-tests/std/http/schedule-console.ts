// What `rt jobs` asks the process (044 FR-022), through its socket.
// @setting: jobs.storage=/tmp/rt-program/jobs
import { readDir, remove } from "rt:fs";
import { schedule } from "rt:http";
import { unix } from "rt:net";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const FOLDER = "/tmp/rt-program/jobs/run";

let runs = 0;

schedule(
  "clean",
  "0 3 * * *",
  async () => {
    runs += 1;
    if (runs === 2) {
      throw new TypeError("broken");
    }
  },
  { timezone: "Europe/Madrid" },
);
schedule("never", "0 0 30 2 *", async () => {});

async function socket(): Promise<string> {
  for await (const { name } of readDir(FOLDER)) {
    if (name.endsWith(".sock")) {
      return `${FOLDER}/${name}`;
    }
  }
  throw new Error("no socket");
}

async function ask(path: string, question: string): Promise<string> {
  const stream = await unix.connect(path);
  await stream.write(question);
  await stream.write("\n");
  let answer = "";
  for (let more = await stream.read(); more !== null; more = await stream.read()) {
    answer += more.toText();
  }
  await stream.close();
  return `${question}: ${answer.trimEnd()}`;
}

export async function run(): Promise<string> {
  await sleep(Duration.millis(100));
  const path = await socket();
  const lines: string[] = [];
  for (const question of [
    "list",
    "run clean",
    "run clean",
    "history clean",
    "run other",
    "history never",
    "list",
  ]) {
    lines.push(await ask(path, question));
  }
  await remove("/tmp/rt-program", { recursive: true });
  return lines.join("\n");
}
