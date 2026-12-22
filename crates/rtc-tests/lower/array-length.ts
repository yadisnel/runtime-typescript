export function run(): string {
  const values = [1, 2, 3, 4];
  values.length = 2;
  values.push(9);
  let out = `${values.length} ${values[2]} ${values[3]}`;
  values.length = values.length;
  values.length -= 3;
  out += ` ${values.length} ${values[0]}`;
  return out;
}
