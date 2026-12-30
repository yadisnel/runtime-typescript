// A server that gets its certificate from the authority of the tests (032 FR-008).
export default {
  fetch(): Response {
    return new Response("here");
  },
};
