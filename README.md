<div align="center">

# Meridian

**Screen-native browser automation for the real desktop.**

Drive Chrome and Edge the way a person does: by looking at the screen and using the real mouse and keyboard.
No DOM, no WebDriver, no DevTools protocol required.

<p>
<a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
<img alt="Platform: Windows" src="https://img.shields.io/badge/platform-Windows-0078D6.svg">
<img alt="Engine: Rust" src="https://img.shields.io/badge/engine-Rust-b7410e.svg">
<img alt="SDK: TypeScript" src="https://img.shields.io/badge/SDK-TypeScript-3178c6.svg">
<img alt="Version" src="https://img.shields.io/badge/version-0.1.0-informational.svg">
</p>

[Documentation](docs/README.md) · [Getting Started](docs/getting-started.md) · [API Reference](docs/api-reference.md) · [Architecture](docs/architecture.md)

</div>

---

## Why Meridian

Conventional automation frameworks depend on the page's DOM, which makes them fragile against shadow roots, canvas apps,
anti-automation scripts and frequent front-end changes. Meridian works at the level the user does:

- **Observes** a browser window through a window-level capture (works even when the window is behind others).
- **Reads** the screen with the operating system's built-in OCR and returns text with pixel coordinates.
- **Acts** through genuine OS input events: smooth mouse movement, Unicode typing and keyboard shortcuts.
- **Shows its work** with a glowing frame around the window under control, so operators always know what is automated.

## Features

| Capability | Description |
|---|---|
| Window discovery | Finds open Chrome / Edge / Firefox windows and locks onto one by persistent id, process or title |
| Window picker | Let the operator choose the target window by clicking it |
| OCR search | Locate text, wait for text, click text, with tolerance for case and Turkish characters |
| Real input | `SendInput`-based mouse, keyboard and scrolling |
| Flows | Declarative step-by-step runner with reporting and an interactive `--step` mode |
| Visual status | Cyan = running, yellow = waiting, green = done, red = failed |
| TypeScript SDK | Typed, promise-based API on top of a Rust engine |
| Optional CDP bridge | Launch a browser you own and move cookies/session state when needed |

## Architecture at a glance

```
 TypeScript SDK  (packages/meridian)
        |  JSON over stdin/stdout
 Rust engine     (engine/)  ->  window · capture · ocr · find · input · highlight · session
        |
 Windows APIs    EnumWindows · PrintWindow · Windows.Media.Ocr · SendInput
```

Details in [docs/architecture.md](docs/architecture.md).

## Quick start

Requirements: Windows 10/11, Rust (stable), Node.js 20+.

```powershell
git clone https://github.com/hacimertgokhan/meridian.git
cd meridian
npm install
npm run build
```

```ts
import { Meridian, flow, step } from 'meridian';

await using meridian = await Meridian.launch();

console.log('Click the browser window you want to automate…');
const win = await meridian.pickWindow();

await flow(win, 'Google search', [
  step('Open Google', async (w) => {
    await w.goto('https://www.google.com');
    await w.waitForIdle();
  }),
  step('Search', async (w) => {
    await w.type('meridian automation');
    await w.press('Enter');
  }),
  step('Wait for results', (w) => w.waitForText('All', { timeout: 10_000 })),
  step('Capture', (w) => w.screenshot({ path: 'result.png' })),
]);
```

### Command line

```powershell
meridian list                          # open browser windows
meridian pick                          # choose a window with the mouse
meridian highlight <window>            # mark a window
meridian shot <window> -o screen.png   # screenshot
meridian ocr <window> --words          # all text with coordinates
meridian find <window> "Sign in"       # locate text
```

`<window>` is a window id or part of its title.

## Repository layout

```
engine/              Rust engine and CLI (meridian.exe)
packages/meridian/     TypeScript SDK
examples/            Runnable samples (npm run example:google, …)
docs/                Documentation
```

## Platform support

Windows only today. macOS and Linux backends are on the [roadmap](docs/roadmap.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Please use the automation only on systems and accounts you are authorised to operate.

## Author

Created and maintained by **Hacı Mert Gökhan**.

## License

[MIT](LICENSE)
