# static-files-warp

Warp filter for embedding `static-files` resources.

## Usage

```toml
[dependencies]
warp = "0.4"
static-files = "0.3.1"
static-files-warp = "0.4"

[build-dependencies]
static-files = "0.3.1"
```

```rust, ignore
use static_files_warp::resource_files;

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

let routes = resource_files(generate());
let server = warp::serve(routes).run(([127, 0, 0, 1], 8080));
```

## Version compatibility

- Crate version tracks the `warp` line (`0.4.x` for `warp` `0.4.x`).
- `static-files` API lines are separate Cargo features: default `static-files-03`, optional legacy `static-files-02`.
- Adding a new `static-files` compatibility line is an additive feature; changing the default or removing a line is a breaking version change.
- Supports `ResourceFiles::new(path, files)` with `do_not_resolve_defaults()`, `resolve_not_found_to(...)`, and `resolve_not_found_to_root()`.
