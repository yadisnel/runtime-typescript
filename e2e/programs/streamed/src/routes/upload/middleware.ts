import { bodyLimit } from "rt:http";

const MOST: i64 = 2 * 1024 * 1024 * 1024;

export default bodyLimit(MOST);
