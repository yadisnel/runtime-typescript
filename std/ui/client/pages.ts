// What a page of a program with links or actions runs: it is the module that the page loads.
import { document, isDevelopment } from "./dom.ts";
import { follow, scan, whenWhole } from "./hydrate.ts";
import { start } from "./router.ts";

if (isDevelopment) {
  follow();
}
whenWhole(() => {
  scan(document);
  start();
});
