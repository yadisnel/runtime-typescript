// What a page runs when `observability.rum` is on.
import { base, sample } from "./sent.ts";
import { measure } from "./vitals.ts";

measure(`${base}/_rt/vitals`, sample);
