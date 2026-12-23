// The members of a union of functions may take a different number of arguments.
declare const code: string | number;
const shown: string = code.toString(); code.toString(2); code.toString("2"); code.valueOf();
declare const log: ((text: string) => void) | ((text: string, level?: number) => string);
log("a"); log("a", 1); const logged: string = log("a"); log();
declare const both: { run(a: string, b: number): void } | { run(a: string): void } | { run(): void };
both.run("a", 1); both.run("a"); both.run();
declare const first: { at(a?: string): string } | { at(a: string): string };
first.at("a"); first.at();
export { shown, logged };
