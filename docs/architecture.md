# Architecture

```
TypeScript SDK ── JSON-RPC over stdin/stdout ──► Rust engine ──► Windows APIs
```

## Engine modules (`engine/src`)

| Module | Responsibility | Technique |
|---|---|---|
| `window` | Find windows, lock onto a persistent identity | `EnumWindows`, process name |
| `picker` | Operator selects a window | Hover + click, Esc cancels |
| `capture` | Window pixels (BGRA) | `PrintWindow(PW_RENDERFULLCONTENT)` |
| `ocr` | Words and coordinates | `Windows.Media.Ocr` |
| `find` | Text matching | Case and Turkish-character tolerant |
| `input` | Real mouse and keyboard | `SendInput` |
| `highlight` | Status frame | Layered overlay window |
| `session` | Guarded high-level API bound to one window | — |
| `rpc` | Protocol used by the SDK | `meridian serve` |

## SDK (`packages/meridian`)

`engine.ts` spawns `meridian serve` and multiplexes requests; `window.ts` exposes the ergonomic API;
`flow.ts` adds step reporting; `cdp.ts` / `browser.ts` provide the optional CDP bridge.

## Design principles

- Locked target: a `Window` always refers to the same window.
- Visible automation: the frame shows what is being driven.
- Real input: actions are indistinguishable from a person using the machine.
