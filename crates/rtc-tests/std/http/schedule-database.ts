// The runs of the jobs in a database, here one of SQLite in memory.
// @std: jobs/leader
import "rt:http/jobs_database";
import { Leader, sharedBoard } from "rt:jobs/leader";
import { useDatabase } from "rt:sql";
import { sqlite } from "rt:sqlite";
import { Timestamp } from "rt:time";

const lines: string[] = [];

interface Line {
  place: i64;
  run: string;
}

export async function run(): Promise<string> {
  const db = sqlite.open(":memory:");
  useDatabase(db);
  const board = sharedBoard();
  if (board === undefined) {
    return "no board";
  }
  lines.push(`nothing: ${await board.read("a.b") === undefined}`);
  lines.push(
    `first: ${await board.write("a.b", "one", 0)}, again: ${await board.write("a.b", "two", 0)}`,
  );
  lines.push(
    `next: ${await board.write("a.b", "two", 1)}, late: ${await board.write("a.b", "three", 1)}`,
  );
  const found = await board.read("a.b");
  lines.push(`${found?.state} ${found?.revision}`);
  await board.record("a.b", 0, "x");
  await board.record("a.b", 0, "y");
  await board.record("a.b", 1, "z");
  const runs = await db.sql<Line>`select place, run from rt_job_runs order by place`;
  lines.push(runs.map(({ place, run }) => `${place} ${run}`).join(", "));

  lines.push(`${await board.line("a.b", 0)} ${await board.line("a.b", 2)}`);

  const [one, other] = [new Leader(board, "job"), new Leader(board, "job")];
  const second = Timestamp.parse("2026-12-22T17:46:00Z").epochSeconds;
  const { signal } = new AbortController();
  const turn = await one.claim(second, signal);
  lines.push(`taken: ${turn !== undefined}, held: ${await other.isHeld(second)}`);
  await turn?.end();
  lines.push(
    `the other: ${await other.claim(second, signal) === undefined}, last: ${await other.open() === second}`,
  );
  await db.close();
  return lines.join("\n");
}
