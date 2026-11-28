# Getting Started

## Requirements

- Windows 10 or 11 (Windows OCR language packs for the languages you read)
- Rust stable toolchain
- Node.js 20 or newer

## Build

```powershell
npm install
npm run build          # engine (cargo) + SDK (tsc)
```

The engine is built to `engine/target/release/meridian.exe`. The SDK looks for it in
`MERIDIAN_ENGINE` first, then `packages/meridian/bin/meridian.exe`. Point the variable at your build if needed:

```powershell
$env:MERIDIAN_ENGINE = "$PWD\engine\target\release\meridian.exe"
```

## First script

```ts
import { Meridian } from 'meridian';

await using meridian = await Meridian.launch();
const win = await meridian.window({ process: 'chrome' });
await win.goto('https://example.com');
await win.waitForText('Example Domain');
await win.click('More information');
```

## Examples

```powershell
npm run windows           # list windows
npm run pick              # pick a window with the mouse
npm run example:google    # Google search flow (add -- --step to confirm each step)
```

## Tips

- Select windows by title or process for repeatable scripts; numeric ids change as windows come to front.
- Use `waitForText` / `waitForIdle` instead of fixed sleeps.
- Set `debug: true` in `Meridian.launch` to see engine diagnostics.
