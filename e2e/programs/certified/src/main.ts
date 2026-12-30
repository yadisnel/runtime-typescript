// A server that gets its certificate from the authority of the tests.
export default {
  fetch(): Response {
    return new Response("here");
  },
};
