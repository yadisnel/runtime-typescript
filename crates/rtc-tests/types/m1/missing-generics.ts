import { Base, type Iterator, type Shape } from "./absent";
class One extends Base<string> {}
class Two implements Iterator<string>, Shape<number> {}
interface Three extends Iterator<string>, Shape<number> {
  size: number;
}
const four: Iterator<string> | Shape<number> | undefined = undefined;
class Plain {}
class Five extends Plain<string> {}
export { Five, four, One, type Three, Two };
