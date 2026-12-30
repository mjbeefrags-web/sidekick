# Threat model

## What's worth protecting

Files and text on the PC, the API key, conversations and memories, the person's intent (nothing happens that they didn't mean), and the update channel.

## Who we don't trust

| Source | Why |
| --- | --- |
| Models | They may follow instructions hidden in what they read |
| Attachments, clipboard, window titles, screens | Written by others |
| The page (WebView2) | It renders model output |
| Ollama and Claude replies | They arrive over a connection and may be malformed or huge |
| The network and the release host | An update is code |

Trusted: Windows, the signed-in Windows account, the Rust core, the person. A program already running as the same Windows user can do what Sidekick can, and isn't something Sidekick can stop.

## Threats and answers

| Threat | Answer | Checked by |
| --- | --- | --- |
| A document tells the model to act | Ask mode has no actions. Do mode asks every time, and the card names the document | `tests/agent.rs`, app tests |
| The model invents a tool or arguments | Fixed list, strict schemas, unknown fields refused | `tests/agent.rs` |
| The card shows one thing and does another | Built by the core, bound by fingerprint, checked again before running | `tests/agent.rs` |
| Hidden or reversed characters in the card | Shown as `[U+202E]`. Control characters refused | Unit tests, `tests/agent.rs` |
| Long text hides its ending | Must be scrolled to the end before Allow works | App tests |
| A stray key or click approves | 0.7 s settling time, and the key counts only inside the card | App tests |
| Reading outside added folders | Real path checked through the open file handle. Links, network paths and device names refused | Unit tests |
| Reading secrets inside a folder | Refused by name and folder. The list can't be complete | Unit tests |
| Private text reaches a new recipient | The core compares with what was on screen and asks before old messages go to someone new | `tests/agent.rs`, interface tests |
| The page is compromised | No network, no scripts from elsewhere, commands listed per window, no command takes a path or a key back out | App tests |
| The key leaks | Credential Manager only. It never returns to the page, and isn't in the database or logs | App tests |
| A web address carries data out | Only http and https, no sign-in details in the address. The whole address is shown before opening | Unit tests |
| Endless loops or cost | Limits on turns, calls, time, size and reply length | `tests/agent.rs` |
| A false update | Signature and version checked against a key built into the app | [Test report](../release/TEST-REPORT.md) |

## Accepted risks

- Someone who takes over the page could press buttons on the person's behalf, including Allow. The core limits this to the five listed actions.
- Text in a picture or file can still mislead an *answer*. Approvals protect actions, not opinions.
- The database isn't encrypted.
- Whoever controls the GitHub repository and the signing key controls what every copy installs. See [Security review](SECURITY-REVIEW.md).
