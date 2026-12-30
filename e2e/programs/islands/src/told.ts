/** What a person does on the page, and what the program is told of it: a line for each thing. */
export const told = `<script type="module">
const said = [];
const say = (what) => said.push(what);
const until = async (right) => { while (!right()) { await new Promise((next) => setTimeout(next, 10)); } };
const [likes, touched, far] = document.querySelectorAll("rt-island");
const isReady = (island) => island.hasAttribute("data-r");
const button = likes.querySelector("button");
const row = likes.querySelector("li");
await until(() => isReady(likes));
say("same nodes " + (button === likes.querySelector("button") && row === likes.querySelector("li")));
say(likes.textContent);
button.click();
await until(() => likes.textContent.includes("Likes: 2"));
say(likes.textContent);
say("the same row " + (row === likes.querySelectorAll("li")[1]));
button.click();
await until(() => button.disabled);
say(likes.textContent);
say("islands " + document.querySelectorAll("rt-island").length);
say("waiting " + isReady(touched) + " " + isReady(far));
touched.querySelector("button").dispatchEvent(new Event("pointerover", { bubbles: true }));
await until(() => isReady(touched));
far.querySelector("button").scrollIntoView();
await until(() => isReady(far));
say("end");
await fetch("/seen", { method: "POST", body: said.join("\\n") });
</script>`;
