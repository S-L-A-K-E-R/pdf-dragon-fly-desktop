<img src="src-tauri/icons/128x128.png" width="72" alt="">

# PDF Dragonfly for the desktop

Change anything in a PDF, in its own font. This is the desktop version of
[PDF Dragonfly](https://github.com/s-l-a-k-e-r/pdf-dragon-fly-website), with the same features. It also

- opens PDFs from your file manager and saves them where they are,
- uses the fonts installed on your computer when a PDF lacks a letter,
- works without internet, with all 180 font families included.

**[Download it](https://github.com/s-l-a-k-e-r/pdf-dragon-fly-desktop/releases)** for Windows, Mac and Linux, or
[use it in your browser](https://s-l-a-k-e-r.github.io/pdf-dragon-fly-website/).

## Build it

You need [Rust](https://rustup.rs), [Trunk](https://trunkrs.dev), the Tauri command line
(`cargo install trunk tauri-cli`) and, on Linux, the
[packages Tauri lists](https://tauri.app/start/prerequisites/).

```sh
git clone --recurse-submodules https://github.com/s-l-a-k-e-r/pdf-dragon-fly-desktop
cd pdf-dragon-fly-desktop
rustup target add wasm32-unknown-unknown
cargo run --release --manifest-path website/Cargo.toml -p font-library -- fetch website/web/fonts   # once
cargo tauri dev      # try it
cargo tauri build    # make the installers
```

The interface and the engine live in the website's repository, which is included here as the submodule
`website`. To take over its newest version, run `git submodule update --remote`.

The installers are not signed, so Windows and macOS ask before they open the app the first time.

## Release it

1. Raise `version` in `Cargo.toml` and update `RELEASE_NOTES.md`.
2. In Actions, open Build and choose "Run workflow". It leaves a draft release with every installer.
3. Open the draft under Releases and publish it.

## License

[MIT-0](LICENSE): do what you like, no credit needed.
