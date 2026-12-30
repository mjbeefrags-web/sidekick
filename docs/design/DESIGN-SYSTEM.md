# Design system

**One idea:** colour shows where words go. Teal is this PC, amber is anywhere else. The text cursor, the line under the message box and the marks beside each reply carry it. Everything else is ink on a quiet surface, so the accent never competes with decoration. It always comes with an icon and words.

## Colour

| Name | Light | Dark | Use |
| --- | --- | --- | --- |
| surface | `#f6f7f9` | `#202227` | Window |
| raised | `#ffffff` | `#282b31` | Fields, cards |
| line | `#dde0e6` | `#363a42` | Dividers |
| line-strong | `#878e9b` | `#747b88` | Edges of controls |
| ink | `#1d2026` | `#ecedf0` | Text, main buttons |
| muted | `#596070` | `#a6abb6` | Secondary text |
| local | `#0b7360` | `#5cc8b0` | This PC |
| away | `#8f5400` | `#f0b04a` | Elsewhere |
| danger | `#b3273c` | `#ff8291` | Deleting, failure |

Defined once, in [`theme.css`](../../apps/desktop/src/theme.css).

## Type

Instrument Sans, bundled. Cascadia Code for code. Four sizes: 12.5 for notes, 13.5 for controls, 15 for reading, 22 for titles. Sentence case everywhere.

## Components

Buttons (main, plain, quiet, danger), icon buttons, text fields, switches, choice rows, dialogs, menus, notices and the approval card. Native elements where Windows' WebView has good ones, Radix for menus.

The **approval card** is the one loud element: a strong edge, the action as its title, exact values, and "Don't allow" focused first.

## Motion

Only to show that something is working, or that something changed. It's off when Windows or Settings asks for less.

## Accessibility

- Everything works from the keyboard, with a visible focus ring. The app tests walk through every control.
- Dialogs keep focus inside and return it afterwards.
- Replies are announced when finished, not word by word.
- Usable down to 640 × 440.
- Not done: a session with a screen reader user, or an audit by an accessibility specialist.
