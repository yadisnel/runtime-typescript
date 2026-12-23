// A module that fails when it is initialized (005 FR-014).

function limit(text: string): number {
  const value = Number(text);
  if (Number.isNaN(value)) {
    throw new RangeError(`'${text}' is no limit`);
  }
  return value;
}

const LIMIT = limit("many");

export default {
  fetch(): Response {
    return new Response(`${LIMIT}`);
  },
};
