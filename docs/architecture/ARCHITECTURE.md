# Architecture

```mermaid
flowchart LR
  subgraph page["Interface (WebView2, untrusted)"]
    L[Launcher]
    M[Main window]
  end
  subgraph shell["Desktop shell (Rust, Tauri)"]
    C[Commands, listed per window]
    W[Windows, tray, shortcut, updates]
  end
  subgraph core["sidekick-core (Rust)"]
    E[Engine]
    A[Agent loop]
    P[Permissions and approvals]
    T[Tools]
    S[(SQLite)]
    PR[Providers]
  end
  L & M -->|ids and text only| C --> E --> A
  A --> P --> T
  E --> S
  A --> PR
  PR --> O[Ollama]
  PR --> CL[Claude]
  T --> OS[Windows APIs]
```

| Folder | Holds |
| --- | --- |
| `crates/sidekick-core` | Everything that decides something. No user interface, so it can be tested alone |
| `apps/desktop/src-tauri` | Windows, tray, shortcut, updates and the list of commands. As thin as it can be |
| `apps/desktop/src` | React interface. It shows state and sends intentions |
| `tests/app` | Drives the built program with real windows and keys |

## Rules that hold it together

1. **The page is not trusted.** It names things by id. It never supplies a path, a tool call or the contents of an approval. Its content policy allows no network and no outside scripts.
2. **The model only proposes.** `agent.rs` takes each call through: known tool, valid arguments, allowed by mode and settings, approved if needed, then all of that again right before it runs.
3. **One place for each promise.** File access goes through `context/folders.rs`, text for approval through `context/visible.rs`, and what goes to whom through `Engine::check_agreed`.
4. **The database is written by the core only**, in WAL mode, with numbered migrations, a daily backup and recovery from damage.

## A reply, step by step

1. The page sends text, ids of attachments, and the destination it is showing.
2. The engine finds the real destination, and refuses if it differs or if earlier messages would reach someone new without a yes.
3. The question is saved, then the run starts in its own task. Text arrives about 30 times a second and is saved every 2 seconds.
4. Tool calls pass the checks above. Each is recorded in the activity history, with who allowed it.
5. The reply ends as complete, stopped, failed or interrupted, and is saved as that.

Both windows get the same events, so a reply started in the launcher can be read in the main window.

## Adding a tool

Add a variant to `ToolName` with its risk, limits and schema, then a typed argument struct and a `Step` in `tools/actions.rs`. The compiler points out the rest. A tool with risk 2 or higher can't be set to run without asking.
