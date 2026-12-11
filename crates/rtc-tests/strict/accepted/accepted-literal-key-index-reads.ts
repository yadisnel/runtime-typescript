// milestone: M0
interface Settings {
  width: number;
  height: number;
  title: string;
}

function main(): void {
  const s: Settings = { width: 640, height: 480, title: "window" };
  console.log(s["width"], s["height"], s["title"]);
  const key = "title" as const;
  console.log(s[key]);
  const values = [10, 20, 30];
  console.log(values[1] ?? -1, values[3] ?? -1);
}

main();
