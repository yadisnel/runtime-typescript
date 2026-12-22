// @throws: rt_property_type_fail: mode
class Panel {
  kept = 0;
  set mode(value: number) {
    this.kept = value;
  }
}

export function run(): string {
  const panel = new Panel();
  panel.mode = 3;
  return `${panel.kept} ${panel.mode}`;
}
