export function run(): string {
  const part = { a: 5 };
  const whole = { get a() { return 1; }, set b(value: number) {}, ...part };
  const kept = { ...part, get a() { return 1; } };
  return `${whole.a} ${kept.a} ${Object.keys(whole).join()}`;
}
