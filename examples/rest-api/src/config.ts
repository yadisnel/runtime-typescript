// The settings of the API. They come from the environment.
import { config, defineConfig } from "rt:config";
import type { Pattern } from "rt:validate";

interface Settings {
  /** Where the PostgreSQL with the books is. */
  database: string & Pattern<"^postgres(ql)?://">;
}

defineConfig<Settings>({
  database: {
    env: "DATABASE_URL",
    default: "postgres://postgres@localhost/postgres",
    secret: true,
  },
});

export function settings(): Readonly<Settings> {
  return config<Settings>();
}
