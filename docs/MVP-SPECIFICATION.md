# MVP specification

| Part | What it must do | Where it's checked |
| --- | --- | --- |
| Launcher | Open over any app with one shortcut, return the focus, keep a draft, resize to its content | `tests/app/run.mjs` |
| Conversation | Stream, stop, retry, answer again, survive a crash, search, delete | `tests/app/run.mjs`, `tests/agent.rs` |
| Context | Files, clipboard, window title, window picture, picked screen, system status. Each can be inspected and removed | `tests/app/run.mjs` |
| Ask | Reading tools only | `tests/agent.rs` |
| Do | Actions, each shown and confirmed | `tests/agent.rs` |
| Remember | Saves exact words, no model | `tests/app/run.mjs` |
| Providers | Ollama and Claude, with clear errors | `tests/agent.rs`, `tests/claude.rs`, `tests/live_ollama.rs` |
| Settings | Eleven sections: general, providers, models, shortcuts, permissions, privacy, memory, appearance, updates, troubleshooting, about | `src/app.test.tsx` |
| Updates | Tell the person, install on their word, check the signature | [Test report](release/TEST-REPORT.md) |

## Tools

| Tool | Risk | Default |
| --- | --- | --- |
| Active window title, screen capture, system status, read files | 1, reading | Ask |
| List folders, search file names | 1, reading | Allowed in folders the person added |
| Open web page, open file, copy to clipboard, create note, save to memory | 2, reversible | Always asks. Can only be turned off |
| Anything sensitive or irreversible | 3 | Not built |

Limits for one reply: 8 turns, 16 tool calls, 6 calls in a turn, 10 minutes of working time. An approval lasts 5 minutes and works once.

## Assumptions made

- One person, one PC, Windows 10 1809 or later, 64-bit.
- The person installs Ollama and models themselves.
- `Alt+Shift+Space` is the default because PowerToys, ChatGPT, Claude and Copilot use the nearby ones.
- Word documents aren't read in this version.
