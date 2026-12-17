# static-files-warp

[Warp](https://docs.rs/warp/0.4/warp/) filter integration for embedding and serving [`static-files`](https://docs.rs/static-files/0.3.3/static_files/) resources.

## Features

- Embeds static assets through `static-files` and `build.rs`.
- Converts `ResourceFiles` into a [Warp](https://docs.rs/warp/0.4/warp/) [`Filter`](https://docs.rs/warp/0.4/warp/trait.Filter.html) via `into_filter()` or `resource_files()`.
- ETag/conditional request handling, `GET`/`HEAD`, index resolution, and SPA fallback.
- Explicit `static-files` 0.2/0.3 compatibility features.

## Installation

```toml
[dependencies]
warp = { version = "0.4", features = ["server"] }
static-files = "0.3.3"
static-files-warp = "0.4"

[build-dependencies]
static-files = "0.3.3"
```

For the legacy `static-files` 0.2 API:

```toml
static-files-warp = { version = "0.4", default-features = false, features = ["static-files-02"] }
```

## Quick start

Add `build.rs`:

```rust, no_run
use static_files::resource_dir;

fn main() -> std::io::Result<()> {
    resource_dir("./static").build()
}
```

Serve the embedded filter in `src/main.rs`:

```rust, ignore
use static_files_warp::ResourceFiles;

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

#[tokio::main]
async fn main() {
    let filter = ResourceFiles::new("/", generate())
        .resolve_not_found_to_root()
        .into_filter();
    warp::serve(filter).run(([127, 0, 0, 1], 8080)).await;
}
```

For the default root mount without SPA fallback, `static_files_warp::resource_files(generate())` is a convenience constructor.

## Runnable example

A full demo with `build.rs` and embedded assets is in [`examples/demo`](https://github.com/kilork/static-files-warp/tree/main/examples/demo):

```bash
cd examples/demo
cargo run
```

The demo listens on `http://127.0.0.1:8080` (override with `BIND`):

```bash
curl -i http://127.0.0.1:8080/
curl -i http://127.0.0.1:8080/app.js
curl -i http://127.0.0.1:8080/missing-page   # SPA fallback
curl -i -X POST http://127.0.0.1:8080/       # 405 Method Not Allowed
```

## Configuration and behavior

- `ResourceFiles::new(path, generate())` scopes embedded resources to `path`.
- `.do_not_resolve_defaults()` disables directory-to-`index.html` resolution.
- `.resolve_not_found_to("app.html")` or `.resolve_not_found_to_root()` configures SPA routing.
- Responses include `ETag` and `Content-Type`; `If-None-Match` returns `304`, failing `If-Match` returns `412`.
- Unsupported methods return `405` with `Allow: GET, HEAD`.

## Version compatibility

- Crate version tracks the [`warp`](https://docs.rs/warp/0.4/warp/) line (`0.4.x` for [`warp`](https://docs.rs/warp/0.4/warp/) `0.4.x`).
- Default feature: `static-files-03`; optional legacy feature: `static-files-02`.
- Incompatible `static-files` lines are additive features; changing the default or removing one is a breaking version change.

## License

Dual-licensed under `MIT` or the [Unlicense](http://unlicense.org/).
