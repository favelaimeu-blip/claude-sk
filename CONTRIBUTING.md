# Contributing to `claude-sk`

Contributions, bug reports, and pull requests are welcome!

## Prerequisites

- **Node.js** 20+ and **npm**
- **Rust** stable toolchain (`rustup`)
- **Tauri v2** system prerequisites (Xcode Command Line Tools on macOS; WebView2 + MSVC Build Tools on Windows)

## Local Development Setup

1. Install frontend dependencies:
   ```bash
   npm install
   ```

2. Fetch the official `mihomo` core binary and offline Geo databases (not committed to git):
   - **macOS / Linux**:
     ```bash
     ./scripts/fetch-runtime.sh
     ```
     *(Use `./scripts/fetch-runtime.sh --universal` on macOS when packaging a Universal `.dmg`.)*
   - **Windows (PowerShell)**:
     ```powershell
     .\scripts\fetch-runtime.ps1
     ```

3. Run in **Safe Mode** during UI/rule development so your development machine's network, proxy, and timezone are never modified:
   - **macOS / Linux**:
     ```bash
     CLAUDE_SK_SAFE_MODE=1 npm run tauri dev
     ```
   - **Windows (PowerShell)**:
     ```powershell
     $env:CLAUDE_SK_SAFE_MODE = "1"
     npm run tauri dev
     ```

## Verification Before Submitting a PR

```bash
npm run build
cd src-tauri && CLAUDE_SK_SAFE_MODE=1 cargo test
```

## Guidelines

- Keep all local changes strictly reversible (back up before mutating any OS setting).
- Never commit binary sidecars, Geo databases, personal SSH aliases, or real proxy credentials.
- Preserve `safe_mode::assert_mutations_allowed()` checks on every code path that mutates OS proxy, browser policies, timezone, or spawns background processes.
