# API Reference

## `Meridian`

| Member | Description |
|---|---|
| `Meridian.launch(options?)` | Start the engine. Options: `enginePath`, `debug` |
| `info()` | Engine information |
| `windows({ all? })` | List windows (browsers only unless `all`) |
| `window(filter \| id)` | Attach to a window by `{ process, title, index, all }` or numeric id |
| `pickWindow({ all?, timeout? })` | Let the operator click a window |
| `launchBrowser(options)` | Start a browser you own, returning `{ window, browser }` |

Supports `await using` for automatic shutdown.

## `Window`

Properties: `id`, `title`, `process`, `info`.

| Method | Description |
|---|---|
| `refresh()` | Re-read window information |
| `highlight(state?)` / `unhighlight()` | Glowing frame: `active`, `waiting`, `done`, `error` |
| `focus()` | Bring to front |
| `screenshot({ path? })` | Capture the window |
| `read(opts?)` / `text(opts?)` | OCR with word coordinates / plain text |
| `findText(text, opts?)` | All matches |
| `getByText(text, { nth? })` | Returns a `TextLocator` |
| `click(target, opts?)` / `dblclick` | Click text or `{ x, y }` |
| `type(text, { delay? })` | Type Unicode text |
| `press(keys)` | Shortcut such as `ctrl+l`, `enter` |
| `scroll(ticks, at?)` | Mouse wheel |
| `goto(url)` | Navigate via the address bar |
| `waitForText(text, { timeout })` | Wait until text appears |
| `waitForIdle(opts?)` | Wait until the screen stops changing |

## `TextLocator`

`nth`, `click`, `dblclick`, `waitFor`, `all`, `isVisible`, `boundingBox`.

## Flows

```ts
flow(win, name, steps, { interactive?, reporter? }): Promise<FlowResult>
step(title, (win) => Promise<void>): Step
```

On failure the window frame turns red and a `FlowError` is thrown.

## Errors

`MeridianError` carries a `code` (`ErrorCode`). Use `isMeridianError(e, code?)` to narrow.

## `ControlledBrowser`

Optional CDP bridge for a browser launched by Meridian: `firstPage`, `gotoAndLocate`, `navigate`,
`getCookies(domains)`, `setCookies`, `close`.

## Engine CLI

`serve`, `list`, `pick`, `highlight`, `shot`, `ocr`, `find`, `move`. Run `meridian --help`.
