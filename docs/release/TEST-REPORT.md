# Test report

30 December 2026, on Windows 11, Core i9-12900K, 64 GB, GeForce RTX 4060 (8 GB).

## Results

| Suite | Command | Result |
| --- | --- | --- |
| Rust core and shell | `npm run test:core` | 94 passed |
| Interface | `npm run test:web` | 27 passed |
| Whole app, real windows and keys, scripted model | `npm run test:app` | 24 passed |
| Real model on this PC (`qwen3:8b`) | `npm run test:live` | 2 passed |
| The same app tests on the published 0.1.3, on a clean GitHub machine | `npm run test:app` | 24 passed |
| Updating 0.1.2 to 0.1.3 with the button in the app, on a clean GitHub machine | `node tests/app/update.mjs` | Passed. The conversation was kept |
| Lint and types | `npm run check` | Clean |
| Advisories | `npm audit`, `cargo audit` | None that apply. See the [security review](../security/SECURITY-REVIEW.md) |
| Installer, tried by hand | | See below |

The whole-app tests cover setup, a taken shortcut, focus going back, drafts, streaming, stopping, server errors, Ollama closing, refused and approved actions, attachments, memory, the command boundary, content policy, folders, key storage, the smallest window, keyboard use, recovery after a crash and erasing.

## Installer

Tried under a separate name on the same PC, so that no real data was involved.

| Step | Result |
| --- | --- |
| Install without administrator rights | Program, Start menu entry and apps list entry present |
| Start, then start again | Runs. The second start hands over to the first |
| Uninstall as an update does | Data, API key and start-up entry stay |
| Uninstall | Start-up entry gone. Data and API key stay |
| Uninstall with "Delete the application data" | Data and API key gone, nothing left |

Every published version is also installed, started and removed on a clean GitHub machine before it's released. Afterwards the previous version is updated to it from inside the app, and the app tests run on the result.

## Speed

Measured with `npm run measure` on the release build.

| | Median | Worst |
| --- | --- | --- |
| Start to first content | 0.56 s | 0.78 s |
| Shortcut to launcher drawn | 17 ms | 21 ms |
| Sending to first word, with an instant model | 60 ms | 78 ms |
| Processor use in the tray | 1% of one core | 1.6% |
| Private memory in the tray | 123 MB | |

A real model adds its own time to the first word.

## Failures found and fixed

| Failure | Cause | Fix |
| --- | --- | --- |
| Text used the wrong font in the built app | The content policy refused an inlined font | Fonts stay separate files |
| Keys stopped working after answering an approval | The focused button had gone | The focus goes back to the message box |
| The launcher kept running animations while hidden | The page isn't told it's hidden | The shell tells it |
| Suggested shortcut was taken too | Common combinations are used by other apps | Suggestions reordered, and each is tried |
| Settings scrolled sideways in a small window | Fixed side column | It becomes a menu |
| File search listed `node_modules` | Nothing was skipped | Common generated folders are skipped |
| "Idle" processor use of 17% | The measurement was wrong, not the app | Several samples after settling |
| A long address hid the warning on an approval | It sat above the address | It sits beside the buttons, and a test covers it |
| A question from Sidekick could vanish, leaving "Waiting for your answer below" with nothing to answer. In 0.1.1 and 0.1.2 | An older reading of the state arrived after the question and replaced it. A clean, slower machine showed it | News during a reading has it read again. Three tests cover it |
| Uninstalling left the API key even when deleting everything | Wrong name | Fixed, and tried as above |

## Not tested

- Claude with a real key.
- Windows 10, ARM, several screens with different scaling, full-screen games.
- By machine: the Windows screen picker, the file picker, dragging files in, and the tray menu.
- A screen reader session with someone who uses one.
