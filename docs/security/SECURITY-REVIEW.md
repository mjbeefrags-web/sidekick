# Security review

An independent reviewer (an AI agent with no part in writing the code, told to reject if it could) read the code three times. It didn't run anything. The tests that back up the fixes were run separately and are in the [test report](../release/TEST-REPORT.md). This isn't a substitute for a professional penetration test.

| Round | Verdict | Open findings |
| --- | --- | --- |
| 1 | Reject | 4 high, 6 medium, 11 low |
| 2 | Reject, narrowly | 3 medium, 10 low |
| 3 | Release | 3 low, all fixed since |

## What was found and changed

| Finding | Severity | Change |
| --- | --- | --- |
| Ctrl+Enter could approve something just as it appeared | High | Answers are ignored for 0.7 seconds, and the key counts only inside the card. Opening the main window moved to Ctrl+O |
| The card could hide content with reversed text, control characters or length | High | Hidden characters are shown as codes, control characters refused, and long values must be read to the end |
| Changing model sent earlier local messages to the cloud without a word | High | Sidekick asks first, and the core refuses without that yes |
| "Answer again" sent memories that had been left out | High | Each question remembers whether memories go with it |
| The warning about outside text forgot earlier messages | Medium | It covers everything sent to the model, and survives clearing the activity |
| One yes to any remote Ollama model covered them all | Medium | A yes covers one model at one address |
| Some reading was allowed without asking, against the setup's promise | Medium | System status asks, and the wording is exact |
| Common secret files were missing from the refused list | Medium | Longer list, including `.git` |
| "Erase everything" could stop halfway | Medium | Every copy is removed, in one transaction, and problems are reported |
| Update signatures didn't name a version | Medium | They must, so an old build can't be passed off as new |
| The uninstaller looked for the API key under the wrong name | Medium | Fixed, and tried with a real uninstall |
| A long web address could scroll the warning out of view | Medium | It has the same read-to-the-end rule and a shorter limit |
| The signing key was within reach of build dependencies | Medium | Building and signing are separate jobs. The key is only in the second |

The low findings were fixed too. They covered links swapped during reading, size limits, broken settings, `--data-dir` typing mistakes and similar.

## Dependencies

- `npm audit`: 0 known vulnerabilities, development packages included.
- `cargo audit`: 0 known vulnerabilities in 548 crates. Three notices about unmaintained crates (`zvariant`, `zvariant_derive`, `zbus_names`) concern Linux only and aren't part of the Windows program.

## What remains

- Anyone who can push to `main`, or who gets the signing key, can put code on every PC with Sidekick. Use two-factor sign-in on GitHub, keep a copy of the key offline, and consider requiring reviews on `main`.
- The installer has no code-signing certificate, so Windows can't show who made it.
- Whoever takes over the page inside the app could press Allow. The core limits what that can do.
- Password and key files are recognised by name, so an unusual name gets through. Don't add folders that hold secrets.
- Checking a folder's contents while another program swaps links in it is protected for reading files, but not for listing names.
