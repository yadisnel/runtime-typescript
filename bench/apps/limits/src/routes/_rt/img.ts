import { env } from "rt:config";
import { imageRoute, storage } from "rt:storage";

const folder = env.require("PICTURES");

export const GET = imageRoute({
  source: storage.local(folder),
  widths: [640],
  cacheDir: `${folder}-made`,
});
