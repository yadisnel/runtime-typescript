// @throws: ERR_INT_OVERFLOW
import { idiv, i64 } from "rt:num";
export function run(): string {
  return `${idiv(i64.MIN, i64(-1))}`;
}
