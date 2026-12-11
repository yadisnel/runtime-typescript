# Contract: escape rules

| Use of a value allocated at site S | Effect on S |
| --- | --- |
| Local variable, argument to a function whose summary says "does not capture" | none |
| Returned from a function | the caller's classification of the call result applies |
| Stored into a field of an object O | S takes the classification of O |
| Stored into a module binding, `rt:core` local storage, `rt:cache` | heap |
| Captured by a closure C | S takes the classification of C |
| Passed to `setTimeout`, `setInterval`, a server `task`, `submitTo` | heap (copied for `submitTo`, 030) |
| Resolved into a promise awaited only within the request | arena |
| Resolved into a promise stored beyond the request | heap |
| Passed to a native function without the `nocapture` annotation | heap |
| Thrown | the classification of the catch site's use |

Cost rule of FR-005: when a function is called both inside and outside requests, it is compiled twice if it is under
200 IR instructions, and with a branch on the current arena otherwise.
