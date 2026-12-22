export interface TestContext {
  skip(reason: string): never;
}
type Register = (name: string, f: (t: TestContext) => void) => void;
interface Runner {
  (name: string, f: (t: TestContext) => void): void;
  skip: Register;
  only: Register;
}
export declare const test: Runner;
export declare const describe: Runner;
