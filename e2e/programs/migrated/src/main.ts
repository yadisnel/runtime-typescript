// A server whose database is ready before its first request (054 FR-002). `/` has the names of the migrations that ran.
import { env } from "rt:config";
import { migrationStatus, useDatabase } from "rt:sql";
import { sqlite } from "rt:sqlite";

useDatabase(sqlite.open(env.require("DATABASE")));

export default {
  async fetch(_request: Request): Promise<Response> {
    const all = await migrationStatus();
    return new Response(all.filter((one) => one.applied).map((one) => one.name).join(" "));
  },
};
