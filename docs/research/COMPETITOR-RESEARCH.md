# Competitor Research: Launchers and Desktop AI Companions

Research date: 2026-12-29. Every source below was accessed on that date. Scope: decisions for "Sidekick" (working name), a local-first Windows 11 companion opened by a global hotkey.

## How to read the evidence
- **[P]** Primary source: vendor documentation or an official page that was opened and read.
- **[S]** Secondary source, or a search excerpt of a page that was not opened in full. Good for direction, not for quoting.
- **unverified** No reliable source found. Do not build on it without checking.
- **Inference** Our own reasoning, not a sourced fact.

Limits: this was desk research. No competitor app was installed or driven, so there are no timings and no measured window sizes. Where a vendor publishes no size, the entry says unverified.

## Decisions at a glance
| Question | Recommendation |
| --- | --- |
| Default hotkey | `Alt+Shift+Space`, tested at first run and shown to the user before use |
| Fallbacks | `Ctrl+Alt+Space`, then `Ctrl+Alt+Shift+Space`. Never switch silently |
| Do not default to | `Alt+Space`, `Ctrl+Shift+Space`, `Ctrl+Space`, anything with `Win` |
| Dismissal | Hotkey toggles. `Esc` steps back, then hides. Focus returns to the previous app |
| Main differentiator | Show exactly what will be sent, and where, before it is sent |
| Permissions | Show the real operation, not an AI-written summary. Default to asking |
| Name | Keep "Sidekick" as an internal codename only. Plan a rename before public release |

## 1. Product studies
### 1.1 Raycast (Windows and Raycast AI)
Closest benchmark. Windows left beta with 2.0 on 2026-08-25 and reached 2.18 on 2026-12-18 [P: R1, R2].

- **Summon/dismiss:** On a fresh Windows install the default is the **Windows key itself**, replacing Start. The Mac default is Option+Space [P: R3]. `Esc` goes back, and closes from the root. `Shift+Esc` returns to root [P: R4].
- **Window:** Compact or Expanded mode. Opens on the screen with the mouse, the active window, or the primary screen [P: R3]. Pixel size: unverified.
- **Keyboard:** `Ctrl+K` action panel, `Enter` primary, `Ctrl+Enter` secondary, `Ctrl+Shift+Enter` tertiary. `Ctrl+J` sends the selected item to AI Chat [P: R4]. "Return to root" delay runs from immediate to 180 seconds [P: R3].
- **Context:** Screen Awareness adds an attachment card that opens to show app, document, selection and sources included. Captures happen only on request, nothing in the background [P: R5]. That page describes macOS permissions, so parity on Windows is unverified.
- **Permissions:** Ask, Auto and Always Allow modes. Auto is the default on paid plans. Credential reads and destructive actions always ask in Ask and Auto. The card offers Allow (`Enter`), Always allow (`Ctrl+Enter`), Deny (`Esc`). Its description is AI-generated, and shell commands sit behind "Show Command" [P: R6].
- **Privacy:** Says data is not used for training. Images upload to its servers by default, with exceptions for local models when sync is off [P: R7]. Ollama models work in Quick AI and AI Chat [S: R8].
- **Learn:** The inspectable context card, and one consistent action panel on every item.
- **Avoid:** An AI-written approval summary as the main text, `Enter` as the approve key, and taking over the Windows key.

### 1.2 PowerToys Run and Command Palette
The free, first-party baseline. Command Palette is described as the evolution of PowerToys Run [P: M2].

- **Summon/dismiss:** Run uses `Alt+Space` to show or hide, and `Esc` hides [P: M2]. Command Palette uses `Win+Alt+Space` [P: M1]. `Esc` is configurable: clear then back, always back, always dismiss, or always hide [P: M3].
- **Window:** Full palette (default) or a compact search box that expands when results need room. The compact box defaults to 75% from the bottom of the screen. Monitor choice includes mouse, focused window, primary, last position [P: M3]. Pixel size: unverified.
- **Keyboard:** `Alt+1..9` runs a visible result, `Ctrl+K` opens the context menu, `Ctrl+Shift+Enter` runs as administrator. Prefixes include `>` for commands, `??` for web, `=` for calculation, `$` for settings [P: M1].
- **Fullscreen:** Can ignore the shortcut in fullscreen, with an override of three presses in two seconds [P: M3].
- **Permissions:** Not an AI product. External command links ask Run once, Always allow or Cancel, state that the caller cannot be identified, and saved grants can be revoked individually [P: M3].
- **Learn:** Compact-then-expand, fullscreen suppression with an escape hatch, and a list of revocable grants.
- **Avoid:** A settings page that long. Ship good defaults and roughly ten settings.

### 1.3 Claude Desktop quick entry
- **Summon/dismiss:** macOS uses double-tap Option. Windows and Linux default to **`Ctrl+Alt+Space`** [P: C1]. Dismissal behaviour is not documented in the pages read: unverified.
- **Source conflict:** The help-centre article still says quick entry is macOS-only [P: C2]. The configuration reference and the Academy tutorial both describe it on Windows [P: C1, C3]. We treat it as shipped on Windows.
- **Window:** A small window on top of the current app [P: C3]. Size and position: unverified.
- **Context:** On macOS, drag to capture a region or click a window to attach it [P: C2]. Quick-entry screenshots are Mac-only [P: C3].
- **Permissions:** Site access is allow once, always allow, or deny. App control asks per app and lasts for the session [P: C3]. Admins can block persistent approvals, separately for write tools [P: C1].
- **Learn:** Point at a window to attach it, and treat write tools differently from read tools.
- **Avoid:** Documentation that disagrees with the product about whether a feature exists.

### 1.4 ChatGPT desktop for Windows, companion window
OpenAI now has a new ChatGPT app alongside "ChatGPT Classic" [S: O2]. The documented companion window is in **Classic**. Whether the new app has an equivalent is unverified.

- **Summon/dismiss:** `Alt+Space`. It does not work if another app already registered the shortcut, and can be changed in settings [P: O1]. A user request from 2026-08-30 says pressing it again does not hide the window. OpenAI replied with no timeline [P: O3].
- **Window:** Remembers its last position. Resetting the app returns it to bottom centre [P: O1]. Size: unverified.
- **Context/permissions:** Files can be uploaded from the companion window [P: O1]. Permission display there: unverified.
- **Learn:** Remembering position matters for a window people keep open while working.
- **Avoid:** A summon key that does not dismiss, a shortcut that fails quietly, and needing a full app reset to recover the window.

### 1.5 Microsoft Copilot on Windows, Copilot Vision, and Recall
- **Summon/dismiss:** Current support docs list the Copilot key and `Win+C`, opening the full app or a smaller quick view [P: M4]. In December 2024 Microsoft added `Alt+Space` to open and close quick view, and said the first app launched wins a conflict [P: M5]. The current page does not mention `Alt+Space`, so its present default is unverified.
- **Window:** Quick view can be moved and resized [P: M5]. Default size: unverified.
- **Vision:** Started by the user during a voice chat, with a Stop sharing button. It can highlight but cannot click, type or scroll [P: M6]. Microsoft pages differ on retention, from deletion at session end to temporary retention for feedback [S: M7].
- **File access:** Separate File Search and File Read settings [P: M4]. Finding a file and reading it are different permissions.
- **Learn:** Session-scoped sharing with an obvious stop control, and splitting "find" from "read".
- **Avoid:** Retention wording that varies between pages.

**Recall: what the controversy teaches.** Microsoft delayed Recall in 2024 after security criticism and made it opt-in [S: M8]. Today it is off by default, needs Windows Hello, filters sensitive data, shows tray state and can be removed [P: M9]. Even so, Signal blocks it by default [S: M10] and Brave does too [S: M11]. In 2026 a researcher showed that code running as the same user could reach decrypted content. Microsoft closed the report as working as intended [P: M12].

1. **Never capture ambiently.** Opt-in ambient capture still lost trust. Sidekick should have no such feature, not a disabled one.
2. **"Local" is not a security claim.** Malware running as the user can read what the user can. Say so in the threat model and the UI copy.
3. **Encryption at rest does not cover data in use.** Store less, for less time.
4. **Respect other apps' refusals.** If a window blocks capture, report that it is protected. Do not work around it.
5. **First impressions persist.** Recall's fixes did not end the criticism. Launch with the private design.

### 1.6 Linear (keyboard-first patterns)
- **Command menu:** `Ctrl+K` acts on whatever is highlighted or selected, one or many [P: L1].
- **Keyboard:** `C` creates, `J/K` or arrows move, `X` selects, `Shift+arrows` extends, `Esc` clears the selection [P: L1]. `Space` toggles a peek, and holding it shows the peek only while held [S: L2].
- **Redundant paths:** The same action is reachable by key, command menu, context menu and button [P: L1].
- **Summon, window, privacy display:** Not applicable. It is an in-app menu, not a global launcher.
- **Learn:** Select first, then act. Show the shortcut beside every action so the menu teaches the keys.
- **Avoid:** Single-letter shortcuts while a text field has focus. Sidekick is almost always in a text field, so use `Ctrl` or `Alt` chords.

### 1.7 Arc command bar
Arc was scheduled to stop working on 2026-12-22, a week before this report [P: A1]. Treat it as a pattern reference only.

- **Pattern:** One bar for opening a new tab and for switching to one already open [S: A2].
- **Keyboard:** Sources disagree on the Windows key. The help centre lists `Ctrl+T` as New Tab, another source gives `Ctrl+L` for the bar [S: A3, A4]. Dismissal and window size: unverified.
- **Context/privacy display:** unverified.
- **Learn:** One input that finds existing things before creating new ones. Show matching chats and files above "Ask".
- **Avoid:** The "novelty tax". The company acknowledged that novelty and complexity limited adoption [P: A1].

### 1.8 Local AI: LM Studio and Jan
**LM Studio**
- **Summon/window:** No global hotkey or quick window found: unverified. It can minimise to the tray [S: J2].
- **Permissions:** A dialog shows tool arguments before execution, and the user can **edit** them. Allow once or always, manageable in settings [P: J1].
- **Privacy:** Says chats and documents stay on the device when models run locally, and that the app works offline [S: J2, J3].
- **Learn:** Show real arguments, and allow editing before running.
- **Avoid:** Assuming users will accept a full model workbench when they want one quick answer.

**Jan**
- **Summon/window:** A 0.5.12-era checklist mentions an experimental Quick Ask on `Cmd+J` [S: J5]. Current status: unverified.
- **Permissions (agent/CLI docs):** Plain `jan` **auto-approves** tool calls. `--safe` prompts before writes, shell and MCP calls. Prompts show a diff for edits and the command for shell. Grants can last for one thread, and deny always beats allow [P: J4].
- **Learn:** Diff previews, thread-scoped grants, and deny-wins rules.
- **Avoid:** Safety as an opt-in flag. Sidekick's safe mode must be the only default.

## 2. Comparison
| Product | Windows summon | Same key hides | Context shown before sending | Default tool approval |
| --- | --- | --- | --- | --- |
| Raycast | `Win` (fresh install) | unverified | Yes, inspectable card (Mac docs) | Auto on paid plans |
| PowerToys Run | `Alt+Space` | Yes | n/a | n/a |
| Command Palette | `Win+Alt+Space` | Yes | n/a | Asks for external links |
| Claude Desktop | `Ctrl+Alt+Space` | unverified | Attachment (Mac docs) | Asks per site and per app |
| ChatGPT Classic | `Alt+Space` | No, per user report | Uploaded files | unverified |
| Copilot | Copilot key, `Win+C` | Yes for `Alt+Space` quick view (2024) | User-started sharing | Vision cannot act |
| LM Studio | none found | n/a | unverified | Asks, arguments editable |
| Jan (agent) | unverified | unverified | unverified | Auto-approves unless `--safe` |

## 3. (a) Interaction conventions users will expect
Items 1, 2, 4, 5, 6 and 10 follow behaviour documented in the products above. The rest are our synthesis.

1. The hotkey **toggles**. Pressing it again hides the window.
2. `Esc` moves back one level, then hides. It never quits the app or deletes a draft.
3. The input has focus at once. No click is needed before typing.
4. `Up/Down` moves, `Enter` runs the primary action, `Ctrl+Enter` the secondary action.
5. `Ctrl+K` opens actions for the current item, with shortcuts shown beside each one.
6. `Alt+1..9` runs a visible result. `Ctrl+,` opens settings.
7. The window opens on the active monitor, starts compact and expands only when there is content.
8. Hiding returns focus to the previous app and its text selection.
9. Reopening soon after restores the draft. After a delay (suggest 90 seconds) it returns home. Drafts and chats are never lost.
10. The hotkey is ignored in fullscreen games by default, with a visible setting.
11. The app lives in the tray. The tray menu offers Open, Pause hotkey, Settings and Quit.
12. Clicking away hides the launcher, except while an approval is pending, a reply is streaming, or the window is pinned.
13. `Shift+Enter` adds a line. `Ctrl+N` starts a new chat. `Esc` during a reply stops it before anything else.

Order for `Esc`: close popover, deny pending approval, stop reply, clear query, go back, hide. One press does one thing.

## 4. (b) Where Sidekick can be distinctive
Ranked. The first three should define the MVP.

1. **A "what leaves this PC" line on every message.** Beside Send, always show destination and payload: `Local: qwen3 | 1 file, 2.1 KB` or `Cloud: OpenAI | 1 screenshot`. Clicking opens the exact content. Raycast's card shows what was captured. We found no product that shows content **and** destination together before every send. Use different text and icon for local and cloud, not colour alone.
2. **Approvals generated from the operation, not by the model.** App code renders the real command, paths and diff. Model text, if any, is labelled "Sidekick's reason". Focus starts on Deny, and approving needs a deliberate key such as `Ctrl+Enter`, because a user typing in chat can hit `Enter` by accident. Offer Once and This chat. Offer Always only for read-only tools, limited to a named folder.
3. **Summon-time context offered, never taken.** Show chips such as `+ Selected text`, `+ This window`, `+ Clipboard` naming the previous app. Nothing is read until a chip is chosen. The app name in a chip is itself metadata, so keep it on screen and out of the prompt.
4. **Memory as a visible list.** Save only on an explicit "Remember". Each entry shows its text, date and source chat, with edit and delete. When an answer uses a memory, show which one. No inferred profile.
5. **A plain activity log.** Every file read, command run and network request, with time, result and Undo where possible. This is the honest answer to Recall-era suspicion.
6. **Useful with no model configured.** App launch, file find, notes and system facts must work before any API key or download. A first run that opens on "enter API key" loses the user.
7. **PC diagnosis as the signature use case.** "Why is my game stuttering?" answered from real GPU, CPU, memory and process readings, each number shown with its source. Command Palette shows metrics but does not explain them. Vision sees pixels, not counters.

**Do not compete on:** extension count (Raycast), being a file launcher (Command Palette is free), model management (LM Studio), or autonomous computer control.

**Treat attached content as untrusted.** EchoLeak (CVE-2025-32711) used a crafted email to pull data out of Microsoft 365 Copilot, partly through automatically fetched images [S: X1]. So: no automatic remote images in replies, and no attached text may grant a permission.

## 5. (c) Global shortcut
Two platform facts drive this. `RegisterHotKey` typically fails if the combination is already registered, and `Win` combinations are reserved for the OS [P: K1]. Raymond Chen of Microsoft advises against `Ctrl+Alt` shortcuts because `Ctrl+Alt` is AltGr on many keyboards [P: K2].

| Candidate | Known conflicts | Verdict |
| --- | --- | --- |
| `Alt+Space` | Windows window menu [P: K3], PowerToys Run [P: M2], ChatGPT Classic [P: O1], Gemini for Windows [P: K4], Copilot quick view (2024) [P: M5] | Reject. The most contested key |
| `Ctrl+Space` | Chinese IME toggle [P: K3], VS Code suggestions [P: K5], Excel select column [P: K6] | Reject |
| `Ctrl+Shift+Space` | VS Code parameter hints [P: K5], Excel select all [P: K6], Slack huddle mute [P: K7], 1Password Quick Access and Word non-breaking space [S: K8] | Reject. Breaks common work |
| `Win+Space`, `Win+Shift+Space`, `Win+Ctrl+Space` | Input language switching [P: K3] | Reject. Reserved |
| `Win+Alt+Space` | Command Palette [P: M1] | Reject. Reserved |
| `Win+C`, `Win+J`, `Win+H`, `Win+S` | Copilot, Recall, dictation, search [P: K3] | Reject. Reserved |
| `Ctrl+Alt+Space` | Claude Desktop [P: C1], ReSharper for VS Code smart completion [S: K9], AltGr layouts [P: K2] | Fallback 1 |
| `Alt+Shift+Space` | No app default confirmed. An old JetBrains Rider keymap lists it, action unverified [S: K10]. `Left Alt+Shift` may switch input language [S: K11] | **Default** |
| `Ctrl+Alt+Shift+Space` | None found in one search, which is weak evidence. AltGr caveat applies. Awkward to press | Fallback 2 |

**Default: `Alt+Shift+Space`.** It is close to the `Alt+Space` habit without fighting for it, and does not appear in the VS Code or Excel references checked.
**Fallback 1: `Ctrl+Alt+Space`.** Expect it to be taken wherever Claude Desktop runs. Do not offer it first on AltGr layouts.
**Fallback 2: `Ctrl+Alt+Shift+Space`.** The last resort.

"No conflict found" is not "no conflict". Requirements for the implementation:

1. Test registration at first run and show the result. If taken, name the problem and offer the fallbacks. **Never switch silently.**
2. Registration success does not prove the key is free. In-app shortcuts and keyboard-hook tools will not cause a failure (inference). Onboarding should ask the user to press the key and confirm the window appears.
3. Provide a recorder, a clear button and "no hotkey". The tray must always open the app.
4. If a saved hotkey fails at a later start, show one tray notice with a Fix action.
5. Use `MOD_NOREPEAT` so that holding the keys does not flicker the window.
6. Manual tests before release: two input languages with `Left Alt+Shift` switching on, a German or Polish layout, a Japanese or Chinese IME, an elevated window in front, and a fullscreen game. Also check that the previous app's menu bar is not activated when `Alt` is released.

## 6. (d) Naming conflicts for "Sidekick"
> **This is not legal clearance.** It is an informal web search, not a trademark search or legal advice. No claim is made that "Sidekick", or any
> variant, domain or package name, is available. A qualified trademark professional must review the name before any public release.

| Existing use | What it is | Relevance |
| --- | --- | --- |
| **Sidekick OS** (sidekick-os.online) | macOS desktop AI agent in free beta, opened by Option+Space or a floating bubble [S: N1] | **Critical.** Same category, and matches the "Sidekick OS" title in our own brief |
| **Sidekick** (johnbean393) | Open-source macOS app for chatting with a local LLM, with files, memory and tools. MIT, about 3.3k stars [P: N2] | **Critical.** Nearly the same product idea |
| **Shopify Sidekick** | AI commerce assistant. SHOPIFY SIDEKICK is registered in Canada, TMA1415083, 2026-05-29, covering software that includes an AI chatbot [P: N3]. A US application, 98160586, was listed as pending [S: N4] | **High.** Large owner, AI assistant |
| **monday.com Sidekick** | AI work assistant inside monday.com [S: N5] | **High.** Large owner, AI assistant |
| **Sidekick browser** | Productivity browser. Reported closed 2025-08-03 after its team joined Perplexity, with sources disagreeing on the date [S: N6] | Medium. Closed, but search results remain |
| **T-Mobile Sidekick** | Phone line, formerly Danger Hiptop. Wikipedia says T-Mobile owns the Sidekick trademark portfolio [P: N7, not checked against a registry] | Medium to high. Famous consumer technology name |
| **Borland Sidekick** | 1984 DOS pop-up utility opened with `Ctrl+Alt` over other programs, last version Sidekick 99 [P: N7] | Low commercially. A striking precedent for this exact idea |
| **SidekickBar** | Multi-AI sidebar for Windows, macOS and Linux [S: N8] | High. Adjacent and on Windows |
| Others | TrendSpider Sidekick, a text-message assistant, various app-store apps [S: N9] | Crowded search results |

**US filings.** Trademark aggregator sites list several live or pending class 9 SIDEKICK records under different owners, including registrations 7607618 and 7020071 and a 2026 application from Decart.Ai Inc. (99795115) [S: N10]. These were seen in search excerpts only and must be checked in the USPTO's own system.

**Assessment.** The name is descriptive, crowded and already used for desktop AI assistants. Even if it were legally usable, it would be hard to find in search. Adding "OS" makes it worse: it matches an existing product and implies an operating system.

**Recommendation**
1. Keep "Sidekick" as an internal codename. Do not publish installers, domains or store listings under it.
2. Drop "OS" from user-facing text now.
3. Hold the product name, app ID, data folder and protocol name in **one configuration file** so a rename is a small change. Choose a neutral app ID early, because changing it after release can orphan user data and updates.
4. Shortlist three to five coined names and have them professionally checked before beta.

## 7. Open questions
- Does the new ChatGPT desktop app have a companion window on Windows?
- What is Copilot's current `Alt+Space` default?
- Does Raycast Screen Awareness on Windows match its macOS documentation?
- What are the real window sizes and open times? Measure hands-on. Suggested targets (ours, not sourced): visible within 150 ms, about 720 px wide.

## 8. Sources (all accessed 2026-12-29)
**Raycast** R1 https://www.raycast.com/changelog/windows/2-0 | R2 https://raycast.com/changelog/windows | R3 https://manual.raycast.com/settings | R4 https://manual.raycast.com/keyboard-shortcuts | R5 https://manual.raycast.com/ai/screen-awareness | R6 https://manual.raycast.com/ai/ai-extensions | R7 https://manual.raycast.com/ai/raycast-ai-privacy-security | R8 https://manual.raycast.com/ai/local-models

**Microsoft** M1 https://learn.microsoft.com/en-us/windows/powertoys/command-palette/overview | M2 https://learn.microsoft.com/en-us/windows/powertoys/run | M3 https://learn.microsoft.com/en-us/windows/powertoys/command-palette/settings | M4 https://support.microsoft.com/en-us/Microsoft-Copilot/getting-started-with-copilot-on-windows | M5 https://blogs.windows.com/windows-insider/?p=177474 | M6 https://support.microsoft.com/en-us/Microsoft-Copilot/using-copilot-vision-with-microsoft-copilot | M7 https://support.microsoft.com/topic/3c67686f-fa97-40f6-8a3e-0e45265d425f and https://www.microsoft.com/en/microsoft-copilot/for-individuals/privacy | M8 https://www.itpro.com/uk/security/microsoft-backtracks-on-windows-recall-feature-amid-industry-outcry | M9 https://support.microsoft.com/en-us/windows/privacy/privacy-and-control-over-your-recall-experience | M10 https://signal.org/blog/signal-doesnt-recall/ | M11 https://brave.com/privacy-updates/35-block-recall/ | M12 https://www.csoonline.com/article/4159643/microsofts-windows-recall-still-allows-silent-data-extraction.html

**Claude and OpenAI** C1 https://claude.com/docs/third-party/claude-desktop/configuration | C2 https://support.claude.com/en/articles/12626668-use-quick-entry-with-claude-desktop-on-mac | C3 https://academy.claude.com/tutorials/navigating-the-claude-desktop-app | O1 https://help.openai.com/en/articles/9982051-using-the-chatgpt-windows-app | O2 https://help.openai.com/en/articles/20001276-moving-to-the-new-chatgpt-desktop-app | O3 https://community.openai.com/t/feature-request-make-the-windows-companion-window-hotkey-a-toggle/1393652

**Linear, Arc, local AI, security** L1 https://linear.app/docs/creating-issues | L2 https://linear.app/docs/custom-views | A1 https://techcrunch.com/2026/10/22/arc-browser-sunsets-december-22-as-the-browser-company-doubles-down-on-dia/ | A2 https://start.arc.net/master-multitasking | A3 https://resources.arc.net/hc/en-us/articles/20595231349911-Keyboard-Shortcuts | A4 https://windowsreport.com/arc-browser-commands | J1 https://lmstudio.ai/blog/lmstudio-v0.3.17 | J2 https://lmstudio.ai/blog/lmstudio-v0.3.5 (tray) and https://lmstudio.ai/llms-full.txt (offline) | J3 https://lmstudio.ai/app-privacy | J4 https://docs.jan.ai/agent/permissions | J5 https://github.com/menloresearch/jan/issues/4291 | X1 https://arxiv.org/abs/2509.10540v1

**Shortcuts** K1 https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey | K2 https://devblogs.microsoft.com/oldnewthing/20040329-00/?p=40003 | K3 https://support.microsoft.com/en-us/windows/keyboard-shortcuts-in-windows-dcc61a57-8ff0-cffe-9796-cb9706c75eec | K4 https://gemini.google/desktop/ | K5 https://code.visualstudio.com/docs/reference/default-keybindings | K6 https://support.microsoft.com/en-us/accessibility/excel/keyboard-shortcuts-in-excel | K7 https://slack.com/help/articles/201374536-Slack-keyboard-shortcuts | K8 https://1password.community/discussion/126199/1password-8-for-windows-keyboard-shortcuts-conflict-with-word-for-windows-shortcuts (forum, now returns 404) | K9 https://www.jetbrains.com/help/resharper-vscode/Keyboard_shortcuts.html | K10 https://www.jetbrains.com/help/rider/2018.2/Keymaps_Comparison_Windows.html | K11 https://learn.microsoft.com/en-us/answers/questions/5648231/issue-with-right-alt-shift-not-switching-languages

**Naming** N1 https://www.everydev.ai/tools/sidekick-os/llms.txt | N2 https://github.com/johnbean393/Sidekick | N3 https://ised-isde.canada.ca/cipo/trademark-search/2276461 | N4 https://trademarkdir.com/trademark/shopify-sidekick-98160586 | N5 https://monday.com/w/sidekick | N6 https://www.superchargebrowser.com/library/sidekick-browser-shutdown-chrome-alternative/ (sells a competing product) and https://www.trysignalbase.com/news/acquisitions/sidekick-browser-acquired-by-perplexity-acquisition | N7 https://en.wikipedia.org/wiki/Borland_Sidekick | N8 https://alternativeto.net/software/sidekickbar/about | N9 https://completeaitraining.com/ai-tools/sidekick-2/ and https://www.ycombinator.com/companies/textsidekick | N10 https://markinton.com/trademark/sidekick-98349207, https://markinton.com/trademark/sidekick-90827458, https://www.trademarkelite.com/trademark/trademark-detail/99795115/SIDEKICK
