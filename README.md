# Differ

Differ is a local, read-only desktop app for comparing text files. It uses Tauri 2 with a React and TypeScript frontend and a Rust backend. File contents stay on the device; the app does not edit the files.

## Current features

- Choose two files using native file dialogs, or drop two files into the app.
- Review the diff side by side by default, or switch to a unified view.
- Read UTF-8 and BOM-marked UTF-16 text files up to 10 MiB each.
- Treat CRLF, LF, and CR line endings equivalently while preserving final-newline differences.
- Show a user-facing error for unreadable files, oversized files, and malformed or unsupported text encodings.

Folder comparison and other v1 workflows are not implemented yet.

## Requirements

- Node.js and npm
- Rust stable toolchain
- The platform dependencies required by Tauri 2 for your operating system. See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for current details.

## Development

Install the JavaScript dependencies:

```sh
npm install
```

Start the desktop app in development mode:

```sh
npm run tauri dev
```

Run the frontend tests and production web build:

```sh
npm test
npm run build
```

Build the desktop app for the current host platform:

```sh
npm run tauri build
```

## Project layout

- `src/` — React interface, diff presentation, and frontend tests
- `src-tauri/src/` — Rust file reading, text decoding, and diff computation
- `src-tauri/tauri.conf.json` — Tauri desktop window and build configuration
- `docs/research/` and `research/` — platform support and framework research

## License

Differ is licensed under the [MIT License](LICENSE).
