// What a page with an island runs: it is the module that the page loads.
import { document, isDevelopment } from "./dom.ts";
import { follow, scan, whenWhole } from "./hydrate.ts";

if (isDevelopment) {
  follow();
}
whenWhole(() => scan(document));
