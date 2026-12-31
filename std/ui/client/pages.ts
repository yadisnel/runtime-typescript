// What a page of a program with links or actions runs: it is the module that the page loads.
import { document } from "./dom.ts";
import { scan, whenWhole } from "./hydrate.ts";
import { start } from "./router.ts";

whenWhole(() => {
  scan(document);
  start();
});
