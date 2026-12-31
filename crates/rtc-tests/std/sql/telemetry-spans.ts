import { sql } from "rt:sql";
// @std: trace/span
// The span of a query has its statement also when its core has numbers of too many of them.
import { sqlite } from "rt:sqlite";
import { trace } from "rt:trace";
import { tracing } from "rt:trace/span";

let last = "";
tracing.isExported = true;
tracing.sampler = "always";
tracing.export = ({ name, attributes }) => {
  last = attributes.has("db.query.text") ? `${name}: ${attributes.get("db.query.text")}` : last;
};

export async function run(): Promise<string> {
  const db = sqlite.open(":memory:");
  await trace.span("outer", async () => {
    for (let at = 0; at < 600; at += 1) {
      await db.sql`select 1 as ${sql.id(`c${at}`)}`;
    }
  });
  await db.close();
  return last;
}
