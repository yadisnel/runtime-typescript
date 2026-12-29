// divergence: JD-053
// Each sign of Chinese is a word.

export function run(): string {
  const words = new Intl.Segmenter("zh", { granularity: "word" }).segment("你好世界");
  return [...words].map(({ segment }) => segment).join("|");
}

console.log(run());
