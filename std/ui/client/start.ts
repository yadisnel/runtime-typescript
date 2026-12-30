// What a page with an island runs: it is the module that the page loads.
import { document } from "./dom.ts";
import { scan } from "./hydrate.ts";

scan(document);
