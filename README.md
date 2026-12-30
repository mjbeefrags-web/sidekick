# Sidekick

A desktop companion for Windows. Press a shortcut in any app, ask about what's in front of you, and get an answer without switching windows. It runs with models on your own PC, or with Claude if you choose.

### [Download for Windows](https://github.com/mjbeefrags-web/sidekick/releases/latest/download/Sidekick-Setup.exe)

Windows 10 (1809 or later) or Windows 11, 64-bit. The link always gives the newest version. Sidekick then tells you about later versions itself, with an **Update to** button.

![The launcher answering a question about the window behind it](docs/design/screenshots/launcher-answer.png)

## What it does

- **Opens anywhere** with `Alt+Shift+Space`, and hands the keyboard back to your app when it closes.
- **Sees only what you add**: a file, your clipboard, a picture of a window, or system status. You can read and remove each item before it's sent.
- **Three modes.** *Ask* answers and can't change anything. *Do* can also act. *Remember* saves your words on this PC without using a model.
- **Asks before it acts.** Opening a page, copying text or saving a note shows exactly what will happen, every time.
- **Says where your words go.** Teal means this PC. Amber means somewhere else.

![An approval card showing the exact text that will be copied](docs/design/screenshots/approval.png)

## Set it up

1. Run `Sidekick-Setup.exe`. It installs for your account only and needs no administrator rights. The installer isn't code-signed yet, so Windows may show "Windows protected your PC". Choose **More info**, then **Run anyway**.
2. Choose where Sidekick should think:
   - **On this PC**: install [Ollama](https://ollama.com/download), then run `ollama pull qwen3:8b` (about 5 GB, works well with 8 GB of graphics memory). Sidekick never downloads a model by itself.
   - **In the cloud**: paste an Anthropic API key. Anthropic bills you for what you use. The key is kept in Windows Credential Manager.
3. Press the shortcut.

More in the [user guide](docs/USER-GUIDE.md), including troubleshooting and how to uninstall.

## Privacy

There is no account, no usage tracking and no Sidekick server. Conversations stay in a database on your PC, which Sidekick doesn't encrypt. What you send goes only to the model you chose. Sidekick asks GitHub whether there's a new version, and you can turn that off. Details: [privacy](docs/security/PRIVACY-MODEL.md), [security review](docs/security/SECURITY-REVIEW.md), [known limitations](docs/release/KNOWN-LIMITATIONS.md).

## Build it yourself

You need Node 22 or later and Rust. See [Build and install](docs/release/BUILD-AND-INSTALL.md) for the compiler setup.

```
npm install
npm run dev      # run it while you change it
npm run check    # types, lint and tests
npm run build    # make the installer
```

Built with Tauri 2, Rust, React and SQLite. The [architecture](docs/architecture/ARCHITECTURE.md) explains how the parts fit.

Every push to `main` that changes the app is tested, built and published, and installed copies offer it as an update.

No licence has been chosen yet, so all rights are reserved.
