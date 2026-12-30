// What a page runs before anything else when `observability.errors` has an endpoint.
import { Reporter } from "./errors.ts";
import { failing } from "./failures.ts";
import { base } from "./sent.ts";

new Reporter(`${base}/_rt/client-errors`).listen(failing);
