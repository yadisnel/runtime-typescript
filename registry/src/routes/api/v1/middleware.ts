import { rateLimit } from "rt:http";
import { Duration } from "rt:time";

/** Enough for an `rt install` of a large project, which asks for each package once. */
export default rateLimit({ limit: 3_000, window: Duration.minutes(1) });
