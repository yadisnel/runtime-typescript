import { env } from "rt:config";
import { serveDir } from "rt:http";

export const GET = serveDir(env.require("FILES"), { listing: true });
