# Research: 044 Server functions

## R1. Double-submit CSRF with an `Origin` check

- Decision: `__Host-` cookie token plus field or header, and `Origin` verification.
- Reason: works without server state per core and without JavaScript for forms (OWASP CSRF cheat sheet).

## R2. Errors as data for forms

- Decision: `ActionResult` instead of throwing for validation errors, as SvelteKit's `fail()`.
- Reason: a form needs the errors and the values to re-render, with or without JavaScript.

## R3. One lease per run

- Decision: elect the runner per scheduled time instead of a permanent leader.
- Reason: no failover protocol; a dead runner only delays one run by the lease timeout.
