# Brum

Brum is a vector illustration app written in Rust (egui), for desktop and the web. It is being built into one app for vector, pixel and page-layout work. It is in active development and not ready for general use.

## Run

```bash
cargo run --release -p brum
```

The web version, on localhost (needs [Trunk](https://trunkrs.dev) and the `wasm32-unknown-unknown` target):

```bash
cd apps/brum-web && trunk serve --release
```

## Files

Brum documents use the `.brum` extension. The command line tool is `brum-cli`.

## Licence

The code is licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. It includes work by other authors: see [NOTICE](NOTICE) and [ASSETS.md](ASSETS.md) for copyright notices and third-party licences. The Brum name, logo and icon are not covered by these licences.
