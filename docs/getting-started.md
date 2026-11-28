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

The engine is built to `engine/target/release/merhan.exe`. The SDK looks for it in
`MERHAN_ENGINE` first, then `packages/merhan/bin/merhan.exe`. Point the variable at your build if needed:

```powershell
$env:MERHAN_ENGINE = "$PWD\engine\target\release\merhan.exe"
```

## First script

```ts
import { Merhan } from 'merhan';

await using merhan = await Merhan.launch();
const win = await merhan.window({ process: 'chrome' });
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
- Set `debug: true` in `Merhan.launch` to see engine diagnostics.
