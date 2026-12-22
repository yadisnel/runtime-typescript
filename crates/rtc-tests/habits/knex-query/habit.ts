import knex from "knex";

const db = knex({ client: "pg", connection: "postgres://localhost/app" });

export async function adults() {
  return await db("users").where("age", ">", 17).select("name");
}
