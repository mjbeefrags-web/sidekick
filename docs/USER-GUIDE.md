# User guide

## Everyday use

| Key | What it does |
| --- | --- |
| `Alt+Shift+Space` | Open or close Sidekick from any app |
| `Enter` / `Shift+Enter` | Send / new line |
| `Esc` | Stop the reply, or hide the launcher |
| `Ctrl+1`, `Ctrl+2`, `Ctrl+3` | Ask, Do, Remember |
| `Ctrl+N` / `Ctrl+F` / `Ctrl+,` | New conversation / search / settings |
| `Ctrl+O` | Open the main window from the launcher |
| `Ctrl+Enter` | Allow an action once, while its question has the focus |

The line under the message box says where your next message goes. Select it to change the model.

**Adding things.** The **Add** menu adds files (text, PDF, PNG, JPEG), your clipboard, the title or a picture of the window you were using, another window or screen, or system status. Select an item to see exactly what's included, and × to leave it out. PDFs and pictures are read on your PC. A model that can't see pictures gets the text found in them.

**Folders.** Settings > Permissions > Add a folder lets Sidekick find files there by name. It asks before reading what's in a file. Common password and key files are left out.

**Memory.** What you save in Remember mode goes along with your messages until you delete it. Press × beside "1 memory" to leave it out of one message.

## Settings worth knowing

| Setting | Meaning |
| --- | --- |
| Models > How much it can take in at once | Larger fits longer files, but uses more graphics memory. Start at 8,192 tokens |
| Models > Let models think first | Better answers from some models, and much slower |
| Permissions | Off, Ask me or Allow for each kind of reading. Actions always ask |
| Updates | Check now, or turn off the automatic check |

The Claude model chosen by default, `claude-opus-5-6`, needs an Anthropic organisation that allows 30-day data retention.

## When something is wrong

| What you see | What to do |
| --- | --- |
| "Another app is already using…" | Settings > Shortcuts, then pick a suggestion or press your own |
| "Sidekick can't reach Ollama" | Start Ollama from the Start menu, then Check again |
| Very slow replies | The model may not fit in graphics memory. Try a smaller one, or a smaller amount to take in at once |
| "That's more than this model can take in" | Remove an attachment or raise the amount in Settings > Models |
| Can't capture a window | Some apps block capture. Windows running as administrator can't be read by an ordinary app |
| Sidekick doesn't start | Install [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) and try again |
| "Data was damaged" | Sidekick went back to its last daily backup |

Settings > Troubleshooting shows the state of each part and opens the logs. They contain events and timings, not messages or file names.

To test without touching your data, start a separate copy: `sidekick.exe --data-dir D:\SidekickTest`. The path must be complete.

## Uninstall

Settings > Apps in Windows, then Sidekick > Uninstall. This removes the program and its start-up entry. Your conversations and API key stay, in case you install it again, unless you tick **Delete the application data**. To remove them while keeping the app, use Settings > Privacy > Erase everything.
