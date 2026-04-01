# Tauri + Vue + TypeScript

This template should help get you started developing with Vue 3 and TypeScript in Vite. The template uses Vue 3 `<script setup>` SFCs, check out the [script setup docs](https://v3.vuejs.org/api/sfc-script-setup.html#sfc-script-setup) to learn more.

## Development

If you want to stop the dev server with `Ctrl+C` without seeing pnpm's `ELIFECYCLE` banner, start Tauri directly instead of using `pnpm tauri dev`:

```bash
./scripts/tauri-dev.sh
```

`pnpm tauri dev` is shorthand for `pnpm run tauri -- dev`, so pnpm treats an interrupt as a lifecycle-script termination. Running the local Tauri binary directly avoids that wrapper.

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Vue - Official](https://marketplace.visualstudio.com/items?itemName=Vue.volar) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)
