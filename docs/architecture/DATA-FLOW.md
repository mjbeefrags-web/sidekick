# Data flow

## What leaves the PC

| What | To | When |
| --- | --- | --- |
| The conversation so far, attachments, included memories, tool results | The model shown under the message box | When you send. Nothing leaves with a model on this PC |
| A request for `latest.json` | GitHub | 20 seconds after starting, then every 6 hours, unless turned off |
| The installer download | GitHub | When you press Update |
| A web address | Your browser | When you allow it |

There is nothing else: no analytics, crash reports or font downloads. The page itself has no network access.

```mermaid
sequenceDiagram
  participant You
  participant Page
  participant Core
  participant Model
  You->>Page: Text and attachments
  Page->>Core: Text, ids, destination on screen
  Core->>Core: Same destination? Anyone new getting old messages?
  Core->>Model: Prompt with attachments marked as data
  Model-->>Core: Text, or a proposed tool call
  Core->>You: Approval, if it acts or reads
  You->>Core: Allow once
  Core->>Core: Check everything again, then run
  Core->>Model: Result, marked as untrusted
  Core-->>Page: Reply
```

## What is stored

In `%LOCALAPPDATA%\sidekick.desktop.companion`:

| File | Contents |
| --- | --- |
| `sidekick.db` | Conversations with the text of attachments, memories, notes, activity, folders, settings |
| `sidekick.backup.db` | A daily copy. Rewritten when you delete something |
| `logs` | Five days of events and timings |
| `window.json` | Size and position of the main window |
| `webview` | Browser engine files |

The API key is in Windows Credential Manager under the name `Sidekick/anthropic-api-key`. Pictures are held in memory only, for the last eight questions, and never written to disk. The text read from them is stored with the conversation.
