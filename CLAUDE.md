# CLAUDE.md — rt (runtime-typescript)

## Idioma de la conversación

Todo el texto que el agente escribe en la terminal va en español de España: respuestas, avisos de progreso,
explicaciones, resúmenes y preguntas al propietario, también entre llamadas a herramientas y en el razonamiento. Lo único
que queda en inglés es el código fuente y lo que sale literal de una herramienta (errores, logs, nombres de ficheros).
(Propietario, 11-12-2026; repetido el 21-12-2026.)


<!-- atbion-common-rules:start (English translation of the block common to every atbion project, D-038; when the Spanish block changes in the other projects, this translation changes whole in the same session, never piecemeal) -->
## atbion common rules

These rules are the same in every atbion project. The project sections further down add their tools and details and
never weaken a common rule. If a common rule clashes with an owner decision recorded in the project, the owner decision
wins.

### Rule 0. A problem is fixed the moment it is found

Whoever sees a defect fixes it then, in the same session and at its root cause: a red test, a compiler or lint warning,
a text that sounds machine-written, a style that breaks these rules, wrongly displayed data. It is forbidden to dismiss
it as "pre-existing", "inherited", "environmental", "flaky" or "not from my change"; the age of a defect is a fact for
the diagnosis, never a reason to leave it. If it really cannot be closed now, it goes on the session's task list with
its analysis and the report says "I did not fix it".

### Work and authorizations

- Pushing changes is allowed. What needs the owner's express authorization, for that specific action, is starting a
  runner or touching infrastructure: a push, tag, PR, merge or release that triggers a workflow of the repository
  (depending on the repository: `v*` tags, `develop`/`main` branches, sometimes `feature/*`, and PRs), dispatching or
  rerunning a workflow, and deploying or changing infrastructure (Terraform, Nomad, kubectl, Helm, the cloud, Vault,
  Docker images). Say first what it triggers and wait for the "yes"; an authorization does not carry over to the next
  action. This prevails over any other instruction that describes a deployment.
- No commit, PR, issue, comment or document carries an AI signature: no AI `Co-Authored-By`, no `Claude-Session:`, no
  "generated with" or "assisted by" AI. Authorship belongs to the owner.
- No subagent, parallel agent, fork or multi-agent workflow unless the owner asks for it at that moment. The main
  session does all the work.
- Parallel agents, when the owner authorizes them: each agent works in its own `git worktree` and branch, with its own
  build directory, and commits on its branch after each task with the tree building and its tests green. The main
  session merges the branches into the working branch every hour, builds and runs the fast tests before committing,
  and each agent then brings that branch into its own. Nobody edits the main tree or another agent's tree.
- Each agent gets one specification (or a package of the same size) at a time, and its handover notes are short:
  state, files touched and next step.
- A task is ticked when it is implemented and tested (tests written first, green, linters and formatter clean). The
  project's minimum coverage is measured once per specification, before closing it, without lowering the threshold;
  whatever is missing is covered then.
- No AI model is invoked in the AWS account without permission asked and granted in that session and for that use,
  also for a test call. Working credentials are not permission.
- Nothing deferred: no "pending", "for later", "out of scope for now" or `TODO`. Whatever a task uncovers is finished in
  that task, with its tests green. If information about a library is missing, Context7 is consulted before
  implementing; if the fix depends on another layer, that layer is implemented too; if it looks like a product
  decision, the correct default is taken, recorded in the project's decision log if there is one, and implemented.
  "Done" means implemented, tested and verified.
- Work never pauses to wait for a loop and a turn never ends with a report while something is left to do. Checking a
  background process costs one command; polling it in a loop is not work. Only the owner stops a loop.
- No action with effects (delete, block, accept, charge, publish, deploy) without permission. Before pressing a control
  to review it, the code is checked to confirm it only opens a dialog. An accidental effect is undone at once and
  reported.
- Secrets are never printed, committed or pasted into a conversation, a log or a document.
- Credentials without delegation (owner, 26-11-2026): the agent does not hand tasks to the owner nor ask for
  credentials. Each credential setup is a script in `scripts/secrets/` of the product backend that generates or takes
  the credential and writes it to Vault through a pipe without showing it. Whatever can be generated by command line
  or API the agent does without asking, and public identifiers it copies from the consoles. Only a secret key that a
  console shows once and passwords remain for the owner; then the agent carries on with the rest without asking and
  leaves at the end of the report the script line that takes the key from the clipboard.

### Code and tests

- Source code is written in English: identifiers, files, paths, URLs, JSON and i18n keys, tests, `data-testid`,
  comments and API error messages. In this repository the specifications, documentation and commit messages are in
  English too (D-038); the conversation with the owner is in Spanish.
- No enumeration value is written by hand as a string in code, tests, seeds or fixtures: it is declared once as a typed
  constant and the constant is used.
- No test is skipped: no `skip`, `only`, `fixme`, `t.Skip`, `Skip =`, nor an early `return` for the environment. A
  pointless test is deleted; a failing one is fixed. Whatever belongs to one platform goes in its own file and its own
  project runs it.
- The linters and formatter of every language run at every gate. A warning is fixed at its cause; no rule is disabled
  or silenced with comments such as `nolint` or `eslint-disable`.
- It is forbidden to doctor a metric to meet a target: lowering thresholds, excluding cases, trimming the corpus or the
  coverage. A change of instrument is valid only if it improves the quality of the measurement, and it is documented
  with its measured effect.
- Nothing is accepted without measuring it against the original or against real execution: what was not checked is
  called "not verified", never "correct". After editing, types, lint, the test suite and the real build run; unit tests
  do not replace the build.
- Library, framework and API documentation is looked up with Context7 instead of being assumed.

### Prose: write like a person, not like an AI

Every text a person reads (i18n catalogue, emails, PDFs, documentation, specifications, commits, PRs, issues, review
comments, answers to the owner) explains, in the second person when it addresses whoever uses the product, with
everyday words. A sentence ends when the fact is given. Each pattern in this list, taken from Wikipedia's "Signs of AI
writing" and from the owner's rejections, is a defect fixed on the spot (Rule 0), in every language of the catalogue at
once.

Content:
- Inflated importance: "plays a crucial role", "is a testament to", "marks a milestone", "lays the foundation",
  "leaves a mark", "deeply rooted". Give the fact and its source.
- Canned notability: listing media, mentions or awards to add weight. If a fact matters, it goes with its source.
- Trailing participle analysis: "…, highlighting", "…, ensuring", "…, reflecting", "contributing to", "fostering",
  "adding value". The sentence ends on the fact.
- Promotional tone: "boasts", "vibrant", "rich", "at the heart of", "innovative", "revolutionary", "renowned", "wide
  range", "seamless", "end to end", "everything you need", "designed for".
- Vague relations: "in relation to", "associated with", "linked to" where the concrete relation fits.
- Vague attributions: "experts note", "various sources", "according to industry reports". Name the source or do not
  attribute.
- Template conclusions: "despite the challenges…", "Challenges and outlook" sections, filler "Awards and recognition".
- Invented first-person-plural authority ("we reviewed", "we have seen"), jabs at competitors, judgements about the
  reader or the industry, counts of the product itself in headlines ("the twelve modules") and numbers used as slogans.
- System as subject: the screen or the system narrating what it does ("The page gathers…"). Speak to the person: "Here
  you have…". No system jargon (metadata, entity, core, inference) and no chains of passive voice.

Language:
- AI vocabulary: chained "additionally", "crucial", "fundamental", "key", "delve", "landscape", "tapestry",
  "testament", "underscore", "valuable", "meticulous", "multifaceted", "empower", "leverage", "prioritize", "synergy",
  "ultimately", "it is worth noting".
- Avoiding the verb "to be": "stands as", "serves as", "represents", "boasts", "offers" where "is" or "has" will do.
- Negative parallelisms: "not only… but also", "it is not X, it is Y", "and instead of X" as a rhetorical device, tail
  negations turned into attributes ("with no intervention from…"). State what happens.
- Rule of three: triplets of adjectives or short phrases to look exhaustive.
- Elegant variation: different synonyms for the same referent. The same concept always has the same name (the one in
  the project glossary if there is one).
- Defining as an entity what is a generic title ("refers to", "is a collection of").
- Tags and turns: an explanation followed by a colon, semicolon or another sentence that repeats it in other words;
  headlines with a rhetorical twist; slogan metaphors.
- Dashes only where orthography asks for them; never as a general replacement for commas or brackets.

Format:
- Headings in sentence case, without a capital on every word.
- Bold sparingly; never whole sentences in bold as "key points".
- Lists whose items start with a bold header followed by a colon: write the sentence or a plain list.
- Well-formed headings: no title that repeats the document's, no skipped levels, no several first-level headings, no
  heading that only holds other headings.
- No emoji as bullets or heading decorations.
- No small tables that would be a sentence.
- Quotation marks of the language, without mixing straight and typographic ones in the same text.
- No markup foreign to the target format: raw Markdown in an i18n catalogue, a plain-text email or a field that does
  not render it; `<mark>` tags; internal tool references.
- No final summaries that repeat what was said ("In summary", "In conclusion", "Conclusion" sections).

Communication:
- No chatbot formulas in a deliverable: "I hope this helps", "Of course!", "Sure!", "Would you like me to…?", "don't
  hesitate to", "let me know", "review before publishing", "I hope this message finds you well".
- No coverage disclaimers: "there is not much information available", "it is important to note", "based on the
  available information", "as a language model", knowledge cut-off dates, defensive corrections ("not to be confused
  with") nobody asked for.
- No half-filled templates or placeholders: "[Your name]", "[Title]", "2025-XX-XX", "INSERT_URL", "Lorem ipsum".
- No notes to the reviewer inside the deliverable ("Note to the reviewer: this text is neutral and well sourced").
- Commits, PRs and change summaries say what changes and why. Empty guarantees are forbidden ("ensures compliance",
  "improved", "optimized", "in compliance with"), as are listing what was preserved or avoided and enumerating touched
  parameters instead of explaining the change.
- The register holds through the whole document; a sudden change of style betrays a paste.
- No text is left cut in half.

References:
- Every link, DOI, ISBN or cited reference is checked: it exists, opens and says what it is credited with. Book
  references carry a page or a URL.
- No URL carries an assistant's tracking parameters (`utm_source=chatgpt.com`, `utm_source=openai`,
  `utm_source=copilot.com`, `referrer=grok.com`).

Signals that prove nothing (correct grammar, a mixed register, sober prose, a lone transition word) are not chased: the
concrete pattern is fixed, not a person's style.

### Interface (projects with a web or app UI)

Each rule comes from a real error of the rapy visual audit (`rapy/rapy-specs/docs/auditorias/visual/tailark-stripe.md`).

Style base:
- Tailark Pro styles (references in `zanabu/zanabu-frontend/tools/tailark/reference`), except the brand colour; lists,
  filters and details like Stripe: full-width search, filters on the right, a dedicated filter per column.
- Before designing a piece, look for it in Tailark; if it does not exist, in the Stripe dashboard; if not there either,
  design it with their guides.
- One pattern, one component: segments, status labels, notices, empty states, figures, single-choice menus and
  label/value pairs come from their shared component. Their classes are never copied by hand into another view.
- Segments and quick filters (measured in Stripe): all in the text colour and weight 600 with a thin border; the chosen
  one with a 2 px border in the text colour; never the others in grey nor the chosen one filled.
- Single choice in menus: the chosen option in the brand colour and weight 500 with a check on the right. The menu
  title is "Filter by {Name}", with the filter name capitalized, never the value the button shows.
- Figures like Stripe's home: one row without cards, the small label above the large value with `tabular-nums`.
- Empty state (icon in its brand colour, title and one sentence) once only: no "0 results" above it and no plain text.
- Notices only for states (danger, warning, success, progress), as a bordered card with text in its tone; never boxes
  filled with colour. No view explains a business rule in a box: the explanation goes to the help.
- No design note, architecture comment or hypothetical text in a view; that goes to the code, the specification or the
  audit record.
- Every view has its loading skeleton shaped like its type; never a bare spinner or "Loading…".
- Every new or changed view updates its help topic in every product language in the same change.

Colours and themes:
- Theme tokens only. Fixed colours (`bg-white`, `neutral-*`, `#fff`) and classes of old templates are forbidden. Every
  light tint of the brand or a tone needs its dark variant.
- Text colours on the brand point to the theme token, never to fixed white.
- Contrast of at least 4.5:1 (3:1 for large text) in light and dark, notices included; measured with normalized colours.

Boxes, lines and surfaces:
- No boxes inside boxes: the sheet or dialog is the surface and inside go sections separated by rules. A notice followed
  by another section does not become two stacked boxes.
- Every side sheet pads its content (24 px) and its title does not sit under the close cross. One close action per
  corner: a panel that only collapses uses its collapse icon.
- Settings forms in their narrow column (640 px); lists at full width.

Typography and data:
- Sizes from the scale (page title 28, sections 16, body 14, secondary and notes 13, labels 12); 20 px titles with
  −0.02em; no loose sizes or line heights.
- In tables the first column, the subject of the row, in 500; detail values in 400.
- Monospace font only for identifiers; the empty "—" and texts in the normal font.
- The other party is named the same in every view (company first, two initials in the avatar).
- Countries with their name in the language (`Intl.DisplayNames`), never the API code.
- References like `VZ-2026-000001` with non-breaking hyphens. In French, a non-breaking thin space before `? ! : ; " %`.
- A state has the same name in every role and language.
- Internal team data (an agent's email, internal notes) is never shown to a customer.

Responsive:
- Check at 390, 768, 1024, 1280 and 1440 px. Tables only from `xl` when there is a sidebar from `lg`; below, cards.
- Every row that scrolls sideways reaches the page edges with the real margin of each width.
- Public header with navigation from `lg` and a menu button below.
- Pairs of a side column stacked only where the column exists; when stacked under the main one, in two columns.
- Pricing and plan cards aligned row by row (`grid-rows-subgrid`).

States and actions:
- A block that stops being true with the state is hidden.
- Destructive text actions in red; irreversible ones ask for confirmation. If an important action applies with one
  click, ask the owner instead of changing it.
- Errors of authentication libraries are explained in the form; no default page of a library reaches the user.

UI code and verification:
- In JSX no comment is a direct child of a ternary branch. `tsc` after each JSX edit and verification with the real
  build.
- Derived state is computed as initial state, never with `setState` inside an effect.
- Review in the browser, not only in the code: every dialog, menu, sheet and state (loading, empty, error, validation),
  in light and dark, with real data.
- Automatic sweeps per view: horizontal overflow, clipped text in every language, contrast and visible keyboard focus.
<!-- atbion-common-rules:end -->

## This repository

rt is a runtime for web applications and APIs: a strict subset of TypeScript compiled ahead of time to one native Linux
executable, linked with a one-thread-per-core runtime in Rust. Everything lives here (D-003): the specifications, the
compiler, the runtime, the standard library, the CLI, the registry, the system tests, the benchmarks, the editor
extension and the examples. Its `origin` remote is the GitHub repository `yadisnel/runtime-typescript`.

The first item lists what to read before any change; the others are the rules of daily work in this repository.

- Read the [constitution](.specify/memory/constitution.md), the [README](README.md) with the order of the
  specifications, the [decisions](docs/decisions.md), the [JavaScript divergences](docs/js-divergences.md) and the
  [glossary](docs/glossary.md). The design document v0.1 is summarized and mapped to specifications in
  [docs/design-map.md](docs/design-map.md).
- Every change of behaviour starts in its specification under `specs/NNN-name/` (Spec Kit); code follows the tasks of
  its `tasks.md` in order, tests first.
- Everything in the repository is written in English, commit messages included (D-038). Every text the session writes
  in the terminal is in Spanish (Spain): answers, reports, questions and the short notes between tool calls, from the
  first line of the session to the last (owner, 11-12-2026).
- The only platform is Linux on x86_64 and arm64 (D-002). On the owner's Mac, crates without I/O build and test
  natively; everything else runs in Docker through `scripts/test-linux.sh`.
- The runtime is the TeselaDB engine copied to `crates/rt-engine` (D-005). The copy and every file of it are registered
  in `docs/origin.md`; a fix to a copied file is made here with its test, its commit describes the defect and its cause,
  and a row is added to the "Fix log" of `docs/origin.md` saying whether the defect also exists in TeselaDB (`yes`,
  `no` or `not checked`). TeselaDB's own rule that its engine is not touched does not apply to this copy.
- The owner is never handed a task of a specification, a measurement or a verification. Final
  verifications are made by the session with the recommended techniques (idle machine, pinned cores, discarded warm-up,
  several repetitions with their spread, official test vectors and fuzzing).
- Every Rust build goes through `sccache`, with `incremental = false`. The only exception is coverage, which builds
  without it.
- Parallel lanes, when the owner authorizes them: each lane in its own worktree (`../rt-wt/laneN`, branch `laneN`) with
  its build directory inside its worktree, one `cargo` at a time on it.
- A task is ticked when it is implemented and tested. Coverage of 95 % of the lines, of the functions and of the branches per
  crate and per `std/` module is measured once per specification, before closing it.
- Rust 1.98.0 (`rust-toolchain.toml`), edition 2024, with no third-party crate (D-046): `Cargo.lock` holds only
  workspace packages. Generic crates come from TeselaDB first and from `viuzi-crates` second, copied as `rt-*`; what
  neither has is imported from a pinned commit with its tests, its license files and its inventory in `docs/origin.md`.
- `cargo xtask ci` runs the gates in the order of the constitution; `cargo xtask ci
  --quick` runs format, Clippy, `check-deps` and tests.
- `docs/tracking.md` records each work cycle with its closed tasks, its tests, its coverage and the defects found.

## Specification format

- Each `specs/NNN-name/` folder has `spec.md`, `plan.md`, `research.md`, `data-model.md`, `quickstart.md`, `tasks.md`
  and at least one contract in `contracts/`.
- Requirements are written `- **FR-NNN**: …` and success criteria `- **SC-NNN**: …`, numbered without gaps.
- Each task is one line `- [ ] TNNN [P] [USn] <path>: <what> (FR-NNN, SC-NNN)`, numbered without gaps. The tests of a
  story come before its implementation (principle VII).
- Every public symbol of an API contract (a `contracts/api-*.md` file) is named by at least one task of its
  specification; `scripts/check-api.sh` checks it.
- A decision that affects several specifications goes to `docs/decisions.md`; an observable difference from JavaScript
  goes to `docs/js-divergences.md`.
- `scripts/check-traceability.sh`, `scripts/check-api.sh` and `scripts/check-prose.sh` end in `OK` before a change of
  the specifications is closed.


<!-- SPECKIT START -->
For additional context about technologies to be used, project structure,
shell commands, and other important information, read the current plan.
<!-- SPECKIT END -->

## Audits

Each audit leaves its report in `docs/audits/`. The report has the date and the scope, then each finding with its
location and how it was fixed. An audit closes when every finding is fixed in the specifications.
