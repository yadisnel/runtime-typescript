import { rateLimit } from "rt:http";
import { Duration } from "rt:time";

/** `rt login` asks every five seconds. */
export default rateLimit({ limit: 60, window: Duration.minutes(1) });
