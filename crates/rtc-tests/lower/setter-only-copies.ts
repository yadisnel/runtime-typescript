export function run(): string {
  let kept = 0;
  const only = { set a(value: number) { kept = value; }, b: 2 };
  const { b, ...rest } = only;
  const copy = { ...only };
  only.a = 4;
  return `${kept} ${b} ${copy.b} ${Object.keys(rest).join()}`;
}
