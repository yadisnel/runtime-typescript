function* numbers(): number {}

function* nothing(): void {}

interface Shape {
  width: number;
}

function* shaped(): Shape {}

function* fine(): Generator<number, void, unknown> {
  yield 1;
}

function* wide(): object {}

async function* later(): string {}

export { numbers, nothing, shaped, fine, wide, later };
