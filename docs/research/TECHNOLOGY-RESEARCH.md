# Technology Research

Status: decision input for the architecture and ADRs. All sources were accessed on 2026-12-29. Dates in brackets are the page's own update date where it shows one.

How to read this document:

- **Verified**: read from official docs, a package registry, crate source, or observed on the development machine.
- **unverified**: we could not confirm it from a reliable source. Test it before depending on it.
- **Inference**: our reasoning, not a sourced fact.

## 0. Decisions at a glance

| Area | Decision |
|---|---|
| Shell | Tauri 2.13.x. Not v3, which is alpha only. |
| UI | React 19.3, TypeScript 7.1, Vite 8.4, Tailwind 4.3 |
| Core | Rust. All network, file, secret and tool access lives in Rust, never in the webview. |
| Windows API | `windows` **0.62.2**, not the latest 0.101, to match Tauri's types |
| Database | `rusqlite` 0.44 with bundled SQLite 3.55.0 |
| Local AI | Ollama native API (`/api/chat`, NDJSON) |
| Cloud AI | Claude Messages API, API version `2026-10-21`, through a provider trait |
| Secrets | Windows Credential Manager through `keyring` 4.2 |
| Installer | NSIS, per-user |
| Updater | Leave disabled until a signing key and an endpoint exist |

Three findings change the plan or its assumptions:

1. **The build machine has no working native toolchain by default** (section 2.3). This blocks everything else.
2. **An official Anthropic Rust SDK now exists**, in beta (section 5.1). Hand-written HTTP is no longer the only option.
3. **Claude conversations must be append-only** (section 5.4). This affects the database schema, message editing, context attachment and tool toggling.

## 1. Desktop framework

### 1.1 Comparison

| | Tauri 2 | Electron | WinUI 3 / .NET |
|---|---|---|---|
| Current version | 2.13.1 (2026-12-12) [1] | 45.8.2 (2026-12-18) [2] | Windows App SDK 2.7.2 [3] |
| Size | Minimal app can be under 600 KB [4] | Runtime alone is a 158.6 MB zip for win32-x64 [2] | Small if framework-dependent, larger if self-contained [5] |
| Memory | Uses WebView2, which is Chromium. No reliable Windows comparison found, so do not promise savings. | Bundled Chromium. Same caveat. | No web engine. Figures unverified. |
| Startup | Published results conflict. Measure our own. | Same | Self-contained unpackaged apps load slower and use more memory [5] |
| Security model | Rust core plus per-window capabilities for IPC [6] | Context isolation and sandbox on by default; the app author must ship Chromium and Node fixes [7] | Native code with user rights. No web-to-native boundary to defend. |
| Windows API access | Direct, through the `windows` crate | Needs native Node modules or a helper process | Best: first-party projections |
| Maturity | Stable v2. v3 in alpha since 2026-09-13 [1] | Most mature | Mature, Windows only |
| Packaging | NSIS and MSI built in [8] | Separate packaging tools | MSIX or unpackaged; may need a runtime installer [5] |
| Updater | Official plugin, signature mandatory [9] | Available. Details not researched. | Store or App Installer. Details not researched. |
| Development speed | Fast UI, slower Rust builds | Fastest for a web team | Fast in Visual Studio, slower for custom visual design (inference) |

A web search found only blog benchmarks with unclear methods. One GitHub comment reports similar memory use for Tauri and Electron on Windows, which is plausible because both run Chromium. We treat all published ratios as unverified.

### 1.2 Disadvantages of each

- **Tauri 2**: depends on a WebView2 runtime we do not control. A long-running tray app keeps the old WebView2 version until it restarts, which Microsoft calls out as a security concern [10]. Two languages. Rust compile times. A v3 migration is coming.
- **Electron**: large download, and we would own Chromium patching. Node in the main process widens the impact of a compromise.
- **WinUI 3**: no reuse of React, Markdown or web component libraries. Streaming Markdown and code rendering would need more custom work (inference).

### 1.3 Recommendation

**Use Tauri 2.** The deciding factors are small distribution, direct Win32 and WinRT access from Rust, and an IPC boundary that lets us keep secrets and file access out of the webview. WinUI 3 is the credible fallback if WebView2 becomes a problem. Do not justify the choice with memory claims until we have measured them.

## 2. Versions and compatibility

### 2.1 Rust crates

Source: crates.io API, `https://crates.io/api/v1/crates/<name>`.

| Crate | Version | Released | Min. Rust | Notes |
|---|---|---|---|---|
| tauri | 2.13.1 | 2026-12-12 | 1.92 | Uses `windows` ^0.62 |
| tauri-build | 2.8.1 | 2026-12-12 | 1.92 | |
| tauri-plugin-global-shortcut | 2.4.1 | 2026-10-10 | 1.90 | Uses `global-hotkey` ^0.8 |
| tauri-plugin-single-instance | 2.5.5 | 2026-10-28 | 1.90 | Must be registered first [11] |
| tauri-plugin-autostart | 2.7.0 | 2026-10-01 | 1.90 | |
| tauri-plugin-updater | 2.14.1 | 2026-10-28 | 1.90 | |
| tauri-plugin-dialog | 2.9.0 | 2026-11-30 | 1.94 | Folder picker |
| tauri-plugin-opener | 2.7.3 | 2026-11-10 | 1.90 | |
| windows | **0.62.2** | (latest is 0.101.0, 2026-11-30) | | Pin to 0.62, see 2.4 |
| windows-capture | 2.0.1 | 2026-08-08 | not stated | Uses `windows` ^0.62.2, so it matches Tauri |
| rusqlite | 0.44.0 | 2026-12-10 | 1.89 | Bundles SQLite 3.55.0 |
| sqlx | 0.9.1 | 2026-11-18 | 1.94 | Alternative, not chosen |
| reqwest | 0.13.5 | 2026-09-08 | 1.85 | `default-tls` now means rustls |
| tokio | 1.55.1 | 2026-12-27 | 1.85 | |
| keyring | 4.2.0 | 2026-08-29 | 1.88 | 5.0 is alpha |
| anthropic | 0.5.0 | 2026-12-22 | 1.94.1 | Official, beta |

The highest minimum in this set is 1.94.1. The installed Rust is 1.101.0, the current stable, so all of them are satisfied.

### 2.2 npm packages

Source: `https://registry.npmjs.org/<name>`.

| Package | Version | Released | Notes |
|---|---|---|---|
| @tauri-apps/api | 2.13.0 | 2026-11-28 | Keep the same minor as the `tauri` crate |
| @tauri-apps/cli | 2.13.1 | 2026-12-12 | |
| react, react-dom | 19.3.1 | 2026-10-14 | |
| typescript | 7.1.2 | 2026-12-17 | See the lint conflict in 2.4 |
| vite | 8.4.6 | 2026-12-24 | Node ^20.19 or >=22.12 |
| @vitejs/plugin-react | 6.4.0 | 2026-12-22 | Requires Vite ^8 |
| tailwindcss, @tailwindcss/vite | 4.3.5 | 2026-11-06 | Supports Vite 5.2 to 8 |
| vitest | 5.1.2 | 2026-11-25 | Node ^22.12, ^24 or >=26; Vite 6.4 to 8 |
| jsdom | 31.3.0 | 2026-12-13 | |
| @testing-library/react | 16.3.3 | 2026-08-27 | Also needs @testing-library/dom ^10 |
| react-markdown | 10.1.0 | 2025-03-07 | |
| remark-gfm | 4.0.1 | 2025-02-10 | |
| zustand | 5.1.1 | 2026-12-22 | |
| radix-ui | 1.10.1 | 2026-12-27 | Unified package |
| lucide-react | 1.96.0 | 2026-12-23 | |

The installed Node is 26.13.1, which satisfies every engine range above. We checked declared peer ranges only. We did not install or build this set.

### 2.3 Build machine state (blocker)

Observed on 2026-12-29 at about 13:50 local time:

- Rust 1.101.0 is installed, but only the `x86_64-pc-windows-gnu` toolchain. Its folder was not on the PATH of the shell we used.
- No Visual Studio or MSVC Build Tools, no `cl`, and no Windows SDK were found.
- No C compiler was on PATH. `C:\msys64` exists but has no MinGW compiler packages.
- `link` resolves to Git's Unix `link.exe`, which is not a linker.
- WebView2 Runtime 159.0.4402.78, Node 26.13.1 and Ollama 0.40.26 are present.
- A `.toolchain\winlibs` folder with a WinLibs **UCRT** MinGW build appeared in the project while this research was running.

Why it matters: bundled SQLite needs a C compiler. So do common rustls crypto backends.

| Option | For | Against |
|---|---|---|
| **A. MSVC Build Tools + `stable-msvc`** (recommended) | Required by Tauri's prerequisites for Windows, and the toolchain Tauri says gives full support [12] | Large install, needs administrator approval |
| B. Stay on `windows-gnu` with MinGW | No administrator rights if unpacked locally | See below |

Risks of option B:

- The Rust target page says the target has no maintainers, may be demoted, and defaults to **MSVCRT** [13]. A UCRT MinGW build links a different C runtime. Whether the mix works for our dependency set is unverified. An MSVCRT build of MinGW is the closer match.
- Oldest supported tools are Binutils 2.44, GCC 14.2 and mingw-w64 12.0.0 [13].
- `WebView2Loader.dll` must ship beside the executable. `tauri-build` 2.8.1 copies it and `tauri-bundler` 2.11.1 adds it to the NSIS installer (both seen in crate source). Check it on a clean machine.
- Tauri maintainers said in 2022 that they do not really test the GNU toolchain on Windows [14].

Option A, for whoever has approval to install:

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools   # select "Desktop development with C++"
rustup default stable-msvc
```

If option B is used for development, produce the release candidate with option A.

### 2.4 Compatibility traps

1. **`windows` crate**: Tauri, wry and tao use 0.62. `HWND` from 0.101 is a different type from the one Tauri returns. Pin 0.62.2.
2. **`rusqlite` and `sqlx` cannot be combined at these versions.** `rusqlite` 0.44 needs `libsqlite3-sys` ^0.41, and `sqlx-sqlite` 0.9.1 needs <0.41. Cargo allows only one crate to link the native library.
3. **TypeScript 7 and typescript-eslint**: version 8.79.0 accepts TypeScript <6.1 only. Use a linter that does not need the TypeScript API, or pin TypeScript below 6.1 if typed lint rules are required.
4. **`xcap` 0.11** uses `windows` 0.101. It would add a second copy of the crate. Prefer `windows-capture`.
5. **TLS backend**: the default features of `reqwest` 0.13 and `anthropic` 0.5 select rustls with `aws-lc-rs`, which compiles native code. Both offer a `native-tls` feature that uses the system TLS library instead. Use it if the C build fails.

### 2.5 rusqlite or sqlx

**Choose rusqlite.** It exposes the SQLite backup API as a feature, bundles a current SQLite, and needs no build-time database. It is synchronous, so run it on one dedicated writer thread or inside `spawn_blocking`. sqlx's async pool has little value for a single-user local file (inference).

## 3. Windows platform

### 3.1 Global shortcut

- `RegisterHotKey` typically fails if another program already registered the combination [15, 2025-07-01]. `global-hotkey` 0.8.0 maps this to a distinct `AlreadyRegistered` error and sets `MOD_NOREPEAT` (seen in source).
- Windows does not tell us **which** program owns the combination. The function returns only an error code.
- Success does not prove there is no conflict. In-app shortcuts in the focused program are not registered hotkeys, and our registration will take the keys from them (inference).
- Combinations with the Windows key are reserved for the operating system, and F12 is reserved for debuggers [15].

| Combination | Windows use [16] | Verdict |
|---|---|---|
| Alt+Space | Window menu | Avoid as default |
| Win+C | Copilot or search | Reserved |
| Win+Space, Win+Shift+Space, Win+Ctrl+Space | Input language switching | Reserved |
| Ctrl+Space | Chinese IME on/off | Avoid as default |
| Win+Shift+S | Screen snip | Reserved |
| Ctrl+Shift+Esc, Ctrl+Alt+Del, Ctrl+Alt+Tab | System | Reserved |
| **Ctrl+Shift+Space** | Not listed by Microsoft | Suggested default. Some editors use it (unverified). |

Design: try the default at first run. On failure, open the shortcut picker, keep the tray icon as a second way in, and show the state in Settings. Never fail silently. Re-register only after the new combination succeeds.

### 3.2 Bringing the window to the front

- `SetForegroundWindow` works only under listed conditions, for example when the caller received the last input event. Windows can still refuse, and then flashes the taskbar button [17, 2025-10-07].
- Pressing a registered hotkey grants the owner foreground permission [18, 2009]. So call show and focus **directly in the hotkey handler**, before any awaited work.
- If the first attempt fails, tao falls back to sending a synthetic key press (seen in tao 0.38.0 source). Other paths, such as a finished background task, should use a notification instead of taking focus.
- **Read the foreground window before showing ours.** Afterwards, the foreground window is Sidekick.

### 3.3 Foreground window metadata

- Use `GetForegroundWindow`, `GetWindowTextW`, `GetWindowThreadProcessId` and `QueryFullProcessImageNameW`.
- For another process, `GetWindowTextW` reads the caption without blocking on a hung program. It cannot read controls [19].
- `QueryFullProcessImageNameW` accepts `PROCESS_QUERY_LIMITED_INFORMATION` [20]. Ask for only that right, and expect failure for protected processes.
- Window titles can hold private data such as document names or email subjects. Show them to the user before sending, and treat them as untrusted text.

### 3.4 Tray

Use Tauri's built-in tray support. Closing the window should hide it, with an explicit Quit item in the tray menu. Windows 11 may place new tray icons in the overflow area (unverified), so onboarding should not rely on the icon being visible.

### 3.5 Screen capture

| Method | Strengths | Limits |
|---|---|---|
| **Windows.Graphics.Capture** | Current API. System picker gives explicit consent. Yellow border shows that capture is active [21, 2026-12-03]. | Async and Direct3D based. HDR content can look washed out unless handled [21]. |
| WGC by window handle (`CreateForWindow`) | Takes an `HWND`, from Windows 10 1903 [22] | No picker, so **our own UI must provide the consent** |
| GDI `BitBlt` | Simple | May miss hardware-composed content (unverified) |
| `PrintWindow` | Can target one window | Synchronous. The target program does the drawing, so a hung program can block us [23] |

- Hiding the border (`IsBorderRequired = false`) needs a manifest capability and user consent [24]. Behaviour for an unpackaged app is unverified. **Keep the border.** It is honest and avoids the problem.
- `WDA_EXCLUDEFROMCAPTURE` removes our window from captures from Windows 10 2004. Microsoft states that it is not a security guarantee [25]. Tauri exposes it as content protection. It also hides Sidekick from screen sharing, so set it only during our own capture, or offer it as a setting.
- Decision: capture on explicit user action only, show a preview with a remove button, and never write the image to disk by default.

### 3.6 UI Automation

- A normal program cannot read the UI of elevated programs. The `uiAccess` flag needs a signed binary in a secure location, and Microsoft says that programs which are not assistive technologies should not use it [26, 2026-02-19].
- Decision: out of scope for the MVP. Screen capture and the clipboard cover the main need without a broad reading capability.

### 3.7 Storing secrets

| | Credential Manager | DPAPI |
|---|---|---|
| Limit | 2560 bytes per secret (5 x 512) [27] | No small limit documented on the page |
| Scope | User; persistence can be local or roaming [27] | Usually same user and same computer [28] |
| Storage | Managed by Windows and visible to the user | We store the encrypted blob ourselves |

- **Use Credential Manager for API keys.** They fit easily. `keyring` stores passwords as UTF-16, which halves the usable length to about 1280 characters.
- **`keyring` creates credentials with Enterprise persistence by default**, which can roam to the user's other computers (stated in the `windows-native-keyring-store` 1.1.0 source). Pass the `persistence` modifier with the value `Local` when creating the entry.
- Neither option protects against malware running as the same user (inference). State this in the threat model.
- DPAPI's prompt-based flow is deprecated and will be removed in April 2027 [28]. Pass NULL for the prompt structure if DPAPI is ever used.

### 3.8 File path safety

Approved-folder checks are a security boundary. String comparison is not enough.

| Pitfall | Handling |
|---|---|
| `..`, mixed case, `/` and `\` | Resolve first, then compare whole components without case |
| Prefix confusion: `C:\Docs` and `C:\Docs-private` | Compare components, never raw string prefixes |
| Symlinks and junctions | Open the file, then check the path from `GetFinalPathNameByHandleW`, which is fully resolved [29] |
| `\\?\` prefix | Turns off path parsing, including `..` [30]. Reject it in input. Expect it in canonical output, and normalise both sides. |
| UNC `\\server\share` | Reject by default. Opening one can also send credentials to a remote host (inference). |
| `\\.\` device paths | Reject |
| 8.3 short names (`PROGRA~1`) | Resolved by the final-path check |
| Alternate data streams (`file.txt:stream`) | Reject any `:` after the drive letter [31] |
| Device names (`NUL`, `COM1`, `COM¹`, also `NUL.txt`) | Reject in every component [30] |
| Trailing dot or space | Reject [30] |
| `C:file` without a backslash | Relative to that drive's current folder [30]. Require absolute paths. |
| OneDrive placeholders | Reading can trigger a download. Check `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` (0x00400000) and ask first [32]. |
| Hard links | The final path does not reveal other names. Accepted residual risk (inference). |

**Validate the handle that will be read, not only the path**, so that the file cannot be swapped between check and use. For new files, validate the opened parent folder.

## 4. Ollama

Checked against the docs and against the local server, version 0.40.26.

### 4.1 Endpoints

- `GET /api/version` returns `{"version":"0.40.26"}` (observed). Use it as the health check.
- `GET /api/tags` lists models. The live server also returns `capabilities` (for example `["completion","tools","thinking"]`) and `details.context_length`. **The documented schema does not list these two fields** [33], so treat them as optional.
- `POST /api/show` with `{"model": "..."}` returns `capabilities`, `model_info` (with `<family>.context_length`) and a `thinking` object such as `{"values":[false,true],"default":true}` (observed). Use it as the fallback.
- `remote_model` and `remote_host` in `/api/tags` mark models that run elsewhere [33].

**Privacy point:** Ollama can serve cloud models through the same local address. A request to `127.0.0.1` is therefore not proof that data stays on the device. Label any model with `remote_host` as cloud, and apply the cloud consent rules to it.

### 4.2 `/api/chat`

Request fields [34]: `model`, `messages`, `tools`, `format`, `options`, `stream` (default true), `think`, `keep_alive`.

- Messages have `role` (`system`, `user`, `assistant`, `tool`), `content`, and optional `images` and `tool_calls`.
- Images are base64 strings [35]. Send them without a `data:` prefix. Whether a prefix is accepted is unverified.
- The stream is `application/x-ndjson`, one object per line:

```json
{"model":"m","created_at":"...","message":{"role":"assistant","content":"Hel"},"done":false}
{"model":"m","created_at":"...","message":{"role":"assistant","content":""},"done":true,"done_reason":"stop","prompt_eval_count":12,"eval_count":34}
```

- Durations are in nanoseconds. `done_reason` can be `stop` or `length`.
- Network chunks do not line up with lines. Buffer bytes until a newline, and decode UTF-8 only on complete lines.

### 4.3 Tools

- `message.tool_calls[].function` has `name` and `arguments`. **`arguments` is an object**, not a JSON string [34].
- Reply with `{"role":"tool","tool_name":"...","content":"..."}` [36]. No call ID is documented, so return results in call order.
- While streaming, collect `thinking`, `content` and `tool_calls` from every chunk, then send them back as one assistant message [36].
- Offer tools only if `capabilities` contains `tools`.

### 4.4 `think`

- Accepts true, false, null or a string level that `/api/show` lists for the model [37]. Reasoning arrives in `message.thinking` before the answer.
- With no value, the model's default applies. For `qwen3:8b` the default is **on**, so the first visible text can be slow. Show a "thinking" state, and offer a quick mode that sends `false`.

### 4.5 Context window

- The default depends on GPU memory: 4k tokens under 24 GiB, 32k up to 48 GiB, and 256k above that [38].
- 4k is too small for attached files. Always send `options.num_ctx`, limited by the model's own maximum, and expose it in Settings. Larger values use more memory.
- What happens to a prompt that is too long is unverified. Enforce a token budget on our side and tell the user when content is cut.

### 4.6 Errors

- Shape: `{"error":"message"}`, a plain string. Observed for an unknown model: HTTP 404, `{"error":"model '...' not found"}`.
- The server returns 503 when its queue is full [39].
- **After streaming starts, the status stays 200.** An error arrives as an NDJSON object with an `error` field, and some streams end with no error object. A stream without `done: true` is incomplete [39].
- Handle separately: server not running (connection refused), no models installed, model missing, and model still loading (use a long first-token timeout).

## 5. Claude Messages API

### 5.1 Official Rust SDK

- The `anthropic` crate is Anthropic's own client. Its crates.io entry links to `github.com/anthropics/anthropic-sdk-rust`, and the Claude docs cover it [40].
- **It is in beta.** Minor releases before 1.0 can include breaking changes [40]. Versions 0.1.0 to 0.5.0 all came out between 2026-12-16 and 2026-12-22.
- It covers streaming, typed tool input, retries, timeouts, a mock client for tests and the Models API. It has no tool runner, which suits us because our permission gate must own the loop.
- `anthropic-sdk` 0.1.5 (2024) is a different crate. Do not use it.

**Recommendation:** use `anthropic = "=0.5.0"` behind our own `ChatProvider` trait. Nothing outside the adapter should import its types. If it blocks us, the raw contract below is enough for a small `reqwest` client. We have not compiled the SDK on this machine.

### 5.2 Request basics

```
POST https://api.anthropic.com/v1/messages
x-api-key: <key>
anthropic-version: 2026-10-21
content-type: application/json
```

- Version `2026-10-21` **removes `temperature`, `top_p` and `top_k`**. Sending any of them returns 400 on every model [41]. Do not show a temperature control for Claude.
- `max_tokens` is required and covers thinking plus text.
- Prefilling the assistant message returns 400 on Claude 4.6 and later [42].
- The maximum request size is 128 MB [42]. Our own limits should be far lower.
- Call the API from Rust only. The key must never reach the webview.

Current models [43]: `claude-opus-5-6` ($4 / $20 per million input/output tokens), `claude-sonnet-5-6` ($2 / $10), `claude-haiku-5-5` (from $0.10 / $0.50) and `claude-fable-5-2` ($8 / $40). All accept images and tools. Anthropic suggests Opus 5.6 for most workloads. Load the list from `/v1/models` instead of hard-coding it. Organizations with zero data retention should check the retention rules for Opus 5.6 and Fable 5.2 first [43].

### 5.3 Streaming events [44]

| Event | Action |
|---|---|
| `message_start` | Store the message ID and initial usage |
| `content_block_start` | Open a block at `index`: `text`, `thinking`, `redacted_thinking` or `tool_use` |
| `content_block_delta` | `text_delta`, `input_json_delta`, `thinking_delta` or `signature_delta` |
| `content_block_stop` | Close the block. Parse the tool JSON now, not earlier. |
| `message_delta` | `stop_reason` and **cumulative** usage. Can occur more than once. |
| `message_stop` | The only sign of a complete stream |
| `ping` | Ignore |
| `error` | Failure after HTTP 200, for example `overloaded_error` |
| Anything else | Ignore. New event types may be added. |

**Stop reasons** [45]: `end_turn`, `max_tokens`, `stop_sequence`, `tool_use`, `pause_turn`, `refusal`, `model_context_window_exceeded` and `schema_enforcement_failed`.

- Run tools only when the reason is `tool_use`.
- `refusal` arrives with HTTP 200. Show it as a normal state, not as an error.
- Show `max_tokens` and `model_context_window_exceeded` as cut-off answers.

**Tools** [46]:

- Return one `tool_result` per `tool_use`, matched by `tool_use_id`, all in the next user message, and **before** any text. Otherwise the API returns 400.
- A denied permission still needs a result: send `is_error: true` with a short reason.
- Keep file and web content inside `tool_result` blocks, not in `system`.

**Errors** [42]: `{"type":"error","error":{"type","message"},"request_id"}`.

| Status | Meaning for the user | Retry |
|---|---|---|
| 400 | Bad request, or a spend limit you set was reached | No |
| 401 / 402 / 403 | Key, billing or permission problem | No, open Settings |
| 413 | Too much attached | No |
| 429 | Rate limit | Yes, using `retry-after`. Not if `error.details.error_code` is `enforced_spend_limit_reached`. |
| 500 / 504 / 529 | Server problem or overload | Yes, with backoff. Follow `x-should-retry`. |

Log `request_id`. Never log the key or the message content. Do not pin certificates: Anthropic is changing its keys to P-384 and will require TLS 1.3 in the future [42].

### 5.4 Thinking and append-only history

- On Opus 5.6 and Sonnet 5.6, thinking is always on. `disabled` and `enabled` both return 400 [47]. **Leave the `thinking` field out**, and control depth with `output_config.effort`.
- Thinking text is hidden by default. Expect empty `thinking_delta` events and a pause before the answer [44].
- **Prefix check:** on current models, thinking blocks are bound to everything before them. If `system`, `tools` or an earlier message changes, Opus 5.6 and Sonnet 5.6 return 400 [48].

What this means for our design:

1. Store each assistant message's raw content blocks as JSON, including signatures and empty thinking blocks. Rendered text alone is not enough.
2. Fix `system` and `tools` when a conversation starts. Do not put the date, the active window or memories in `system`. Add them to the newest user message.
3. If the user enables or disables a tool, apply it to new conversations. Enforce the change at once in the permission layer.
4. When the user edits or regenerates an earlier message, remove every thinking block after the edit point.
5. When switching provider or model, send text only and leave all thinking blocks out.

### 5.5 `/v1/models` [49]

Pages with `limit` (default 20, maximum 1000) and `after_id`. Useful fields are `id`, `display_name`, `lifecycle`, `line`, `max_input_tokens`, `max_tokens` and `capabilities` (`image_input`, `effort`, `thinking.types`, `structured_outputs`). It also works as a key test that generates no tokens.

## 6. SQLite

- **Mode:** `journal_mode=WAL` with `synchronous=NORMAL`. A power failure can then lose the latest commits [50, 2026-08-25]. That is acceptable for chat history. Use `FULL` on the connection that writes permission grants and the audit log.
- **Checkpoints:** automatic at 1000 pages, about 4 MB. A long-running read can stop the WAL file from being reset [50]. Keep read transactions short, and never hold one open during a model stream.
- **Location:** a local disk only. WAL does not work on network file systems [50]. Use `%LOCALAPPDATA%`, not a roaming or OneDrive folder.
- **Never copy only the `.db` file.** The `-wal` file can hold committed data [50].
- **Corruption bug:** a rare WAL-reset race affects 3.7.0 to 3.51.2 and is fixed in 3.51.3 [50]. The 3.55.0 bundled with `rusqlite` 0.44 is newer. Do not link a system SQLite.
- **Backup:** `VACUUM INTO 'file'` writes a consistent, compact copy without deleted content. The target must not exist or must be empty, and the connection must have no open transaction. An interruption can leave a corrupt copy [51], so write to a temporary name, run `PRAGMA integrity_check`, then rename. The backup API is the alternative for incremental copies, but it restarts when another connection writes [52].
- **Deletion:** deleted rows can remain in the file [51]. After "Delete all data", run `VACUUM` and truncate the WAL, or use `secure_delete`.
- **Also set:** `foreign_keys=ON` and a `busy_timeout` on every connection. Take a backup before each migration.
- The database is not encrypted. Say so in the privacy document.

## 7. Packaging and updates

### 7.1 NSIS or MSI [8, 2026-12-22]

| | NSIS (`-setup.exe`) | MSI (WiX v3) |
|---|---|---|
| Per-user install | Default. No administrator rights. Installs in `%LOCALAPPDATA%`. | Not researched |
| Build needs | Tauri downloads NSIS | Windows only, plus the optional VBSCRIPT feature, which is being deprecated [12] |
| Best for | Consumer download | Managed enterprise deployment |

**Choose NSIS with `installMode: currentUser`.** Set `targets` to `["nsis"]`, because `all` also builds the MSI and brings in the VBSCRIPT requirement. The first bundle build downloads tools from GitHub, so it needs network access.

### 7.2 WebView2 [8]

| Mode | Added size | Internet at install |
|---|---|---|
| `downloadBootstrapper` (default) | 0 MB | Yes |
| **`embedBootstrapper`** | about 1.8 MB | Yes |
| `offlineInstaller` | about 127 MB | No |
| `fixedVersion` | about 180 MB | No, and we would own the patching |
| `skip` | 0 MB | The app does not work without the runtime |

The runtime is part of Windows 11, but Microsoft still advises checking for it [10]. Use `embedBootstrapper`. Because Sidekick stays open for days, suggest a restart from time to time so that WebView2 security updates apply.

### 7.3 Code signing [53, 2026-11-10] [54, 2026-08-17]

- Unsigned: SmartScreen warns, each new version starts with no reputation, and Smart App Control can block the file.
- **No certificate gives instant trust.** EV certificates lost that advantage in 2024.
- Azure Artifact Signing (formerly Trusted Signing) costs about $9.99 a month. It is open to organizations in the USA, Canada, the EU and the UK, and to **individuals in the USA and Canada only**.
- An OV certificate costs about $150 to $300 a year, is available worldwide, and needs a hardware key or cloud HSM.
- The Microsoft Store re-signs MSIX packages for free. Tauri's MSIX support was not researched.
- Tauri signs through `bundle.windows.signCommand` [55].

The release candidate will be **unsigned** unless the product owner supplies an identity. This is an owner decision. State it in the release notes.

### 7.4 Updater [9, 2026-12-21]

- Every update needs a signature from Tauri's own key pair. This cannot be turned off, and it is separate from Authenticode signing.
- **Losing the private key means that installed copies can never be updated.** Keep it outside the repository, with a backup.
- Set `bundle.createUpdaterArtifacts: true`, and provide `TAURI_SIGNING_PRIVATE_KEY` at build time.
- The app exits when installation starts on Windows. Finish database writes in `on_before_exit`.
- Endpoints must use HTTPS unless a setting with "dangerous" in its name is enabled. Do not enable it.

Leave the updater out of the first release candidate, or show it as "not configured". Do not ship a placeholder endpoint.

### 7.5 Tauri configuration

- **Streaming:** use `tauri::ipc::Channel`, not events. The docs describe channels as fast and ordered, and say that the event system is not designed for high throughput [56].
- **CSP:** use a strict policy with no remote sources. Tauri adds nonces to `style-src` and `script-src`, so `'unsafe-inline'` has no effect there, and styles injected at run time can fail **only in the built app** [57]. Test the release build early, especially Radix components and code highlighting.
- **Capabilities:** grant each window only the commands it needs. Expose narrow custom commands, not the generic file system or shell plugins.

## 8. Security guidance that changes our design

Sources: OWASP AI Agent Security [58], OWASP LLM Prompt Injection Prevention [59], and MCP Security Best Practices [60].

| Guidance | What we do |
|---|---|
| Enforce limits in the runtime, not in the prompt [58] | A Rust permission broker decides every tool call. The model cannot grant itself access. |
| Show the exact action and bind approval to it [58] | The approval covers the tool, the exact arguments and an expiry. It is single-use. Any change means a new prompt. |
| Unclassified actions need approval, and failures must deny [58] | Unknown tool, failed check or timeout means deny |
| Avoid approval fatigue [59] | Prompt for writes, deletes, launches and data leaving the device. Reads inside approved folders do not prompt. |
| Outside content is untrusted, and filters are not a boundary [58] [59] | Files, clipboard, window titles, screenshots and tool results are labelled as data. Safety comes from permissions. |
| Rendered Markdown can leak data through image URLs [59] | **Never load remote images.** Block raw HTML. Links open only after a click and show the full address. |
| Images can carry instructions [59] | Text in a screenshot cannot authorise an action |
| Check memory before saving it [58] | Memory is saved only by user action. It can be viewed, edited and deleted. |
| Limit loops and cost [58] | Maximum tool rounds per message, output limits and a visible Stop button |
| Log from the component that executes, with redaction [58] | The broker writes an append-only log without file contents or keys |
| Open links without a shell; allow listed schemes only [60] | `https:` and `http:` only. No `cmd /c start`, `file:` or custom schemes. |
| Local MCP servers run with the user's rights [60] | No MCP in the MVP. Later: show the full command, require consent and restrict access. |

**The main risk is a combination:** private data, untrusted content and a way to send data out, all in one conversation. If a conversation contains untrusted content, any tool that can send data out must prompt, even if it was approved before (inference from the sources above).

## 9. Technical risk register

| # | Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|---|
| 1 | No supported native toolchain on the build machine | Certain | Critical | Install MSVC Build Tools (needs approval). Until then use MinGW and verify the installer on a clean machine. |
| 2 | C runtime mismatch between Rust `windows-gnu` and a UCRT MinGW | Medium | High | Prefer MSVC, or an MSVCRT MinGW. Build a small `rusqlite` test first. |
| 3 | Prompt injection triggers a harmful tool call | High | High | Permission broker, exact-argument approval, few tools |
| 4 | Data leaks through Markdown images or links | Medium | High | Strict CSP, no remote images, link confirmation |
| 5 | A path trick escapes an approved folder | Medium | High | Handle-based checks and tests for every row in section 3.8 |
| 6 | Claude returns 400 after history, tools or system text change | High if ignored | High | Append-only design from section 5.4, with a test for edit and regenerate |
| 7 | Anthropic SDK breaking change | High | Medium | Exact version pin, adapter trait, raw HTTP fallback |
| 8 | Shortcut already taken | High | Medium | Detect, explain and offer the picker; tray as fallback |
| 9 | Window opens without keyboard focus | Medium | High | Focus inside the hotkey handler; test over full-screen and elevated programs |
| 10 | Local context silently too small | High | Medium | Set `num_ctx`, budget tokens, show when content is cut |
| 11 | An Ollama cloud model is presented as local | Medium | High | Check `remote_host`; label it and ask for consent |
| 12 | SmartScreen blocks early users | High if unsigned | High | Decide on signing early; document the warning honestly |
| 13 | UI works in development but breaks under the release CSP | Medium | Medium | Smoke-test release builds from the first week |
| 14 | Updater key lost or leaked | Low | Critical | Offline backup; never in the repository |
| 15 | Capture includes private content | Medium | High | Explicit action, preview, not saved by default |
| 16 | Conversation loss from a bad migration or file copy | Low | High | Backup before migration, `VACUUM INTO`, integrity check |
| 17 | Old WebView2 keeps running in a long-lived process | Medium | Medium | Suggest a restart after runtime updates |
| 18 | Tauri 3 arrives and v2 support winds down | Medium | Medium | Keep the core in a plain Rust crate without Tauri types |

## 10. Open questions for the build

1. Does the chosen toolchain compile `rusqlite` (bundled), the TLS backend and `anthropic` together?
2. How does Ollama treat a prompt longer than `num_ctx`?
3. Cold start time and idle memory of our own release build. Measure both, then publish those numbers only.
4. Does the shortcut give reliable focus over full-screen games? Exclusive full-screen behaviour is unverified.

## Sources

1. https://crates.io/api/v1/crates/tauri and /versions
2. https://github.com/electron/electron/releases/tag/v45.8.2
3. https://api.nuget.org/v3-flatcontainer/microsoft.windowsappsdk/index.json
4. https://v2.tauri.app/start/
5. https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/deploy-overview (2026-11-20)
6. https://v2.tauri.app/security/capabilities/
7. https://www.electronjs.org/docs/latest/tutorial/security
8. https://v2.tauri.app/distribute/windows-installer/ (source updated 2026-12-22)
9. https://v2.tauri.app/plugin/updater/ (source updated 2026-12-21)
10. https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution (2026-10-02)
11. https://v2.tauri.app/plugin/single-instance/
12. https://v2.tauri.app/start/prerequisites/ (source updated 2026-08-20)
13. https://doc.rust-lang.org/nightly/rustc/platform-support/windows-gnu.html
14. https://github.com/tauri-apps/tauri/pull/4319 (2022; read through a search summary)
15. https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey (2025-07-01)
16. https://support.microsoft.com/en-us/windows/keyboard-shortcuts-in-windows-dcc61a57-8ff0-cffe-9796-cb9706c75eec
17. https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow (2025-10-07)
18. https://devblogs.microsoft.com/oldnewthing/20090226-00/?p=19013 (2009-02-26)
19. https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowtextw (2025-07-01)
20. https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-queryfullprocessimagenamew (2024-02-22)
21. https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture (2026-12-03)
22. https://learn.microsoft.com/en-us/windows/win32/api/windows.graphics.capture.interop/nf-windows-graphics-capture-interop-igraphicscaptureiteminterop-createforwindow (2024-04-11)
23. https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-printwindow (2025-07-01)
24. https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession.isborderrequired (2026-07-23)
25. https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity (2025-07-01)
26. https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-securityoverview (2026-02-19)
27. https://learn.microsoft.com/en-us/windows/win32/api/wincred/ns-wincred-credentialw (2025-11-25)
28. https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata (2026-11-02)
29. https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getfinalpathnamebyhandlew (2025-07-01)
30. https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file (2025-04-11)
31. https://learn.microsoft.com/en-us/windows/win32/fileio/file-streams (2025-07-10)
32. https://learn.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants (2025-09-24)
33. https://docs.ollama.com/api/tags
34. https://docs.ollama.com/api/chat
35. https://docs.ollama.com/capabilities/vision
36. https://docs.ollama.com/capabilities/tool-calling
37. https://docs.ollama.com/capabilities/thinking
38. https://docs.ollama.com/context-length
39. https://docs.ollama.com/api/errors and https://docs.ollama.com/faq
40. https://platform.claude.com/docs/en/cli-sdks-libraries/sdks/rust and https://crates.io/crates/anthropic
41. https://platform.claude.com/docs/en/api/versioning
42. https://platform.claude.com/docs/en/api/errors
43. https://platform.claude.com/docs/en/models/overview
44. https://platform.claude.com/docs/en/build-with-claude/streaming
45. https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons
46. https://platform.claude.com/docs/en/agents-and-tools/tool-use/handle-tool-calls
47. https://platform.claude.com/docs/en/build-with-claude/thinking/reference/configuration
48. https://platform.claude.com/docs/en/build-with-claude/preserved-thinking/prefix-checks
49. https://platform.claude.com/docs/en/api/models/list
50. https://www.sqlite.org/wal.html (2026-08-25)
51. https://www.sqlite.org/lang_vacuum.html (2025-07-12)
52. https://www.sqlite.org/backup.html (2025-11-13)
53. https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options (2026-11-10)
54. https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation (2026-08-17)
55. https://v2.tauri.app/distribute/sign/windows/
56. https://v2.tauri.app/develop/calling-frontend/
57. https://v2.tauri.app/security/csp/
58. https://cheatsheetseries.owasp.org/cheatsheets/AI_Agent_Security_Cheat_Sheet.html
59. https://cheatsheetseries.owasp.org/cheatsheets/LLM_Prompt_Injection_Prevention_Cheat_Sheet.html
60. https://modelcontextprotocol.io/docs/tutorials/security/security_best_practices

Notes on method:

- `v2.tauri.app` timed out from this machine. Tauri pages were read from their source in `github.com/tauri-apps/tauri-docs`, branch `v2`.
- Several Ollama, OWASP, SQLite and Electron pages were read through a summarising fetch tool, not word for word.
- Package facts were read from registries and crate source. Nothing was installed or compiled.
