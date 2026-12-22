// @throws: rt_property_type_fail: value
interface Level {
  value: number;
}

function raise(level: Level): number {
  level.value += 1;
  return level.value;
}

export function run(): string {
  const plain = raise({ value: 1 });
  return `${plain} ${raise({ get value() { return 2; } })}`;
}
