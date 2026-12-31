import { rateLimit } from "rt:http";
import { Duration } from "rt:time";

export default rateLimit({ limit: 2, window: Duration.hours(1) });
