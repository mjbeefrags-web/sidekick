# Known limitations

## Before wide use

- **Not code-signed.** Windows shows "Windows protected your PC" on first install.
- **Claude hasn't been tried with a real key.** The connection is tested against a local stand-in only.
- **The name is taken.** Other products, AI ones included, are called Sidekick. Choose another before promoting it.
- **No licence** has been chosen, so nobody else may reuse the code.
- **Little variety in testing.** One Windows 11 PC, and GitHub's Windows Server runner. Not Windows 10, not ARM, not several screens with different scaling.

## What it can't do

- Read Word, Excel or PowerPoint files. PDFs are read by recognising text, up to 20 pages.
- Read windows of apps running as administrator, or those that block capture.
- Undo beyond what the approval says.
- Move or sync data between PCs.

## Worth knowing

- Models that can't see pictures get only the text in them.
- Pictures aren't kept. After a restart, asking again uses the text that was read.
- What tools returned isn't sent again with later questions, only the reply that used it.
- A crash can lose up to two seconds of a reply.
- Small local models often misuse tools. `qwen3:8b` did well in testing.
- Sidekick uses about 125 MB in the background, most of it Microsoft's browser engine.
- The interface is in English only.
