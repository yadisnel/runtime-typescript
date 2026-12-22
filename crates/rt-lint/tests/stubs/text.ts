export declare class Regex {
  static compile(pattern: string, flags?: string): Regex;
  test(text: string): boolean;
}
export declare function re(strings: TemplateStringsArray, ...subs: never[]): Regex;
