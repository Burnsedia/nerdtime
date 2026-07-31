# Spec 08 — Plugin Fixes (Neovim + VS Code)

- **Phase:** 7 · **Branch:** `fix/plugins` · **Depends on:** spec 04 (the shared commands make the CLI `--json` flag trivial)
- **Goal:** make the two dead plugin features work end-to-end and fix the editor-exit races that leave sessions running.

## Background (verified findings, plan C13)

- **nvim `auto_stop` is dead:** `VimLeavePre` (plugin/nerdtime-nvim/lua/nerdtime/init.lua:38-45, 86-99) spawns `nerd stop` via `jobstart` — an async child Neovim kills at process exit before the CLI can write `ended_at`. Sessions stay "active" forever.
- **VS Code status bar is dead on arrival:** `statusBar.ts:36` polls `nerd status --json`, but the CLI has no `--json` flag (`error: unexpected argument '--json'`), so the poll errors every 10s and the bar shows a static fallback.
- **nvim double `setup()`:** plugin/nerdtime-nvim/plugin/nerdtime.lua:8 calls `setup()` unconditionally; the documented user flow calls it again → E174, user customization aborts.
- **VS Code exit/dispose races:** `extension.ts:40-45` fires async `execFile('stop')` in `deactivate()` — the extension host can exit first; `statusBar.ts:44-47` can set `.text` on a disposed `StatusBarItem`.
- Minor: nvim `vim.fn.system('git rev-parse ... 2>/dev/null')` uses a shell; multi-root VS Code tracks only `folders[0]`.

## Requirements

**R1 — nvim auto-stop is synchronous.**
`plugin/nerdtime-nvim/lua/nerdtime/init.lua`:
- `VimLeavePre`: replace `jobstart` with blocking `vim.fn.system({ cli, 'stop' })` (arg-list form — no shell). Add `on_stderr`/error handling is irrelevant for a blocking call; wrap in `pcall` so a missing CLI binary doesn't error the exit flow.
- Keep `jobstart` for start/status (foreground UX), but add an `on_stderr` callback and spawn-failure handling (e.g. `if vim.v.job_start == 0` → print a message) so failures aren't silent.

**R2 — CLI `nerd status --json` + VS Code status bar.**
- Add `--json` to the CLI `Status` command (in the shared commands crate from spec 04 — `StatusCommand` gets a `json: bool` field, or a separate output formatter in the CLI). Emit on stdout:
  ```json
  {"project": "proj" | null, "started_at": "RFC3339" | null, "elapsed_seconds": 123 | null}
  ```
  Human output unchanged when the flag is absent.
- `plugin/nerdtime-vscode/src/statusBar.ts`: keep the 10s poll of `nerd status --json`; parse the JSON; set the bar text to e.g. `$(clock) proj 2h05m` when active, clear it when `project: null`. Guard the poll callback against a disposed item (capture the item; `if (item === undefined) return` before setting text).
- Verify `nerd status --json` with no active session prints `{"project": null, ...}` — the bar must clear, not error.

**R3 — nvim double `setup()` guard.**
- `plugin/nerdtime-nvim/plugin/nerdtime.lua:8`: guard the auto-call with `if not vim.g.nerdtime_loaded then` and set `vim.g.nerdtime_loaded = true` inside `setup()` (init.lua). Use `force = true` on `nvim_create_user_command` as a belt-and-braces so a second setup can't E174.

**R4 — VS Code exit/dispose races + multi-root note.**
- `extension.ts` `deactivate()`: use `execFileSync(cli, ['stop'])` (or an awaited promise with a hard timeout) — the stop must complete before the host exits.
- `statusBar.ts`: dispose guard per R2.
- `tracker.ts:18-37`: keep `folders[0]` behavior but add a README note ("multi-root workspaces track the first folder"); optionally switch `execFileSync('git', ...)` to async with a callback — only if it doesn't change behavior.

**R5 — nvim shell-arg hygiene.**
`init.lua:63,74-83`: replace the `vim.fn.system('git rev-parse ... 2>/dev/null')` shell string with `vim.fn.system({ 'git', 'rev-parse', '--show-current-branch' })` list form (and the commit-hash equivalent).

## Acceptance criteria

- **nvim:** `nvim` → `:NerdtimeStart proj` (or documented keymap) → quit immediately → `nerd status` shows nothing active (the stop completed). A second `require('nerdtime').setup(opts)` in user config does not error (E174 gone).
- **VS Code:** status bar shows the project + elapsed while a session runs, clears when stopped; `cmd+n` / window close while a session runs → `nerd status` shows nothing active.
- `nerd status --json` works and is documented in the CLI help (`nerd status --help`).
- fmt + clippy clean; `cargo test -p nerd` green (the `--json` addition must not break the 47 existing tests — add one for the JSON output).

## Pitfalls

- Neovim Lua: keep the plugin dependency-free (no plenary etc.); pure `vim.api` + `vim.fn` only.
- `vim.fn.system` blocks the UI — that's acceptable **only** in `VimLeavePre` (it's the last thing the editor does); do not use it for start/status.
- VS Code: `execFileSync` in `deactivate()` is acceptable (same rationale); keep a short timeout so a hung CLI can't hang the host.
- `--json` output must be stable for scripts — keep the key names exactly as specified; document in `nerd status --help`.

## Commits

1. `fix: nvim auto-stop runs synchronously on VimLeavePre`
2. `feat: nerd status --json for scriptable status`
3. `fix: vscode status bar consumes nerd status --json`
4. `fix: guard nvim setup double-call and vscode dispose races`
