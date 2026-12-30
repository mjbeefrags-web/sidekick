# ADR 1: Tauri 2 for the desktop app

**Status:** accepted, 2026-12-29

**Context.** Sidekick needs a global shortcut, screen capture, credentials and quick windows from Windows, and a rich streaming text interface. Tauri 2, Electron and WinUI 3 were compared in the [research](../research/TECHNOLOGY-RESEARCH.md#1-desktop-framework).

**Decision.** Tauri 2 with a Rust core and a React interface.

**Why.** Rust can call Windows directly. The boundary between page and core is explicit and listed per window, which suits an app that shows text from strangers. The download is a few megabytes, because Windows already has WebView2.

**Price.** Two languages, and slow release builds. WebView2's version isn't ours to choose. Memory use is that of a browser engine, not of a small native app. The measured figures are in the [test report](../release/TEST-REPORT.md).

**Also decided.** Tauri 3 is an alpha, so it isn't used. The development machine had no Microsoft C++ tools, so local builds use the GNU toolchain. Published builds use Microsoft's, on GitHub's runners.
