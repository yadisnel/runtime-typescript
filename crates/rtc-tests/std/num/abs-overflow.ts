// @throws: ERR_INT_OVERFLOW
import { abs, i32 } from "rt:num";
export function run(): string {
  return `${abs(i32.MIN)}`;
}
