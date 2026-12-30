import { bodyLimit } from "rt:http";

/** The largest archive: 20 MiB. */
export default bodyLimit(20_971_520);
