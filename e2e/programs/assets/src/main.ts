// Gives the addresses of its two files, which the server answers without it.
import styles from "./card.module.css";
import terms from "./terms.txt";

export default {
  fetch(request: Request): Response {
    if (new URL(request.url).pathname !== "/shop/") {
      return new Response("the program", { status: 404 });
    }
    return new Response(`${terms.url} ${styles.card}`);
  },
};
