// A program without the backend that `jobs.leader` names (044 FR-020).
// @setting: jobs.leader=redis
import { schedule } from "rt:http";

export async function run(): Promise<string> {
  try {
    schedule("one", "@hourly", async () => {});
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code ?? "-"} ${error.message}` : "no error";
  }
  return "no error";
}
