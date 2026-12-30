// What a page with an island runs: it is the module that the page loads.
import { document } from "./dom.ts";
import { scan, whenWhole } from "./hydrate.ts";

whenWhole(() => scan(document));
