import { bodyLimit, requestTimeout } from "rt:http";
import { Duration } from "rt:time";

export default [bodyLimit(8), requestTimeout(Duration.millis(300))];
