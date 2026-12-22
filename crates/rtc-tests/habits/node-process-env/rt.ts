import { env } from "rt:config";

export const port: string = env.get("PORT") ?? "3000";
export const host: string | undefined = env.get("HOST");
