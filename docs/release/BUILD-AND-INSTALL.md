# Build and install

To just use Sidekick, download [Sidekick-Setup.exe](https://github.com/mjbeefrags-web/sidekick/releases/latest/download/Sidekick-Setup.exe). See the [user guide](../USER-GUIDE.md) for setup and uninstalling.

## What the PC needs

| To run | To build |
| --- | --- |
| Windows 10 1809 or later, or Windows 11, 64-bit | The same |
| WebView2, already in Windows 11. The installer fetches it if it's missing | Node 22 or later |
| Ollama with a model, or an Anthropic API key | Rust through [rustup](https://rustup.rs). The right version installs itself |
| | A C compiler, see below |

### The C compiler

**Easiest:** install [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with "Desktop development with C++". Nothing else to set up. Published versions are built this way.

**Without Microsoft's tools:** use the GNU toolchain. Unpack [WinLibs](https://winlibs.com) (UCRT, x86_64) to `.toolchain/winlibs`, so that `.toolchain/winlibs/mingw64/bin/gcc.exe` exists, and run `rustup set default-host x86_64-pc-windows-gnu`. The `npm run` commands find it by themselves.

## Commands

```
npm install
npm run dev          # the app, reloading as you edit
npm run check        # types, lint, tests and npm advisories
npm run build        # target/release/bundle/nsis/Sidekick_<version>_x64-setup.exe
npm run test:app     # drives the built program. Takes over the keyboard for a minute
npm run test:live    # talks to your own Ollama. Set SIDEKICK_TEST_MODEL first, e.g. qwen3:8b
npm run measure      # speed, memory and idle use
npm run screenshots  # the pictures in the documents
```

A development copy uses the same data folder as an installed one. Add `--data-dir D:\SidekickTest` to keep them apart.

## Settings that aren't in the app

| Where | What |
| --- | --- |
| `apps/desktop/src-tauri/tauri.conf.json` | Name, identifier, update address and public key, content policy |
| `apps/desktop/src-tauri/capabilities` | Which window may call which command |
| `crates/sidekick-core/src/tools/mod.rs` | Tools, their risk and limits |
