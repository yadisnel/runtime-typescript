// The boundary of every form has the same length, so two forms with the same parts take the same bytes (021 FR-008).
export function run(): string {
  const lengths = new Set<number>();
  for (let i = 0; i < 200; i += 1) {
    const form = new FormData();
    form.append("name", "Ana");
    lengths.add(new Response(form).headers.get("content-type")?.length ?? 0);
  }
  return `${lengths.size} ${[...lengths].join()}`;
}
