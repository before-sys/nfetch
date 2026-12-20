# nfetch

A small Rust program that displays a spinning 3D logo (STL) alongside system information gathered from `fastfetch`.

The logo is rendered using a software rasteriser. The programme can rotate the model around the X or Y axis, colour it in a two‑tone NixOS scheme or a single colour, and auto‑scale so the top and bottom tips are always visible.

The binary embeds `nixos_logo.stl`, so it works out of the box. A custom `.stl` path can be given on the command line.

---

## NixOS users

If you use NixOS you can install `nfetch` from the included flake.

```sh
# show a single frame
nix run . -- --once

# start the animated version
nix run .
```

To install the binary into your user profile:

```sh
nix profile install github:before-sys/nfetch
```

After installation `nfetch` is available anywhere on the system.

### Manual build (without Nix)

```sh
cargo build --release          # needs Rust toolchain
./target/release/nfetch        # run the binary
```

### Using a custom STL

```sh
nfetch --once /path/to/your_logo.stl
```

---

## Other Linux users

On a normal Linux distribution the programme needs `fastfetch` to be on the `PATH` for the system‑info column.

```sh
# install fastfetch from your package manager or source
# e.g. on Debian/Ubuntu: sudo apt install fastfetch

# run nfetch (the binary must be on PATH)
./path/to/nfetch --once
```

If `fastfetch` is not available a small fallback is used, but the info column will be reduced.

---

## Showcase video

The file `showcase.mp4` in the project root demonstrates the default NixOS logo spinning with the two‑tone colour scheme and the system‑information column. It was recorded with the default `--axis-y` (horizontal spin) and no extra rotation flags.

---

## Command‑line reference

| Flag | Effect |
|------|--------|
| `--once`, `-1` | Render one frame and exit |
| `--frames N`   | Render N frames then exit |
| `--axis-x`     | Rotate around the horizontal (X) axis – vertical tumbling |
| `--axis-y`     | Rotate around the vertical (Y) axis – horizontal spin (default) |
| `--rx DEG`     | Initial rotation around X in degrees |
| `--ry DEG`     | Initial rotation around Y in degrees |
| `--rz DEG`     | Initial rotation around Z in degrees |
| `--mono`       | Use a single colour instead of the two‑tone NixOS scheme |
| `--color NAME` | Force a specific colour (cyan, blue, red, green, yellow, magenta, white, orange) |
| `path/to/logo.stl` | Use a custom STL file instead of the embedded NixOS logo |

Example: run the FreeBSD logo with a red mono colour and a –15° tilt:

```sh
nfetch --once --mono --color red --rx -15 /home/before-sys/Downloads/Telegram\ Desktop/freebsd_logo.stl
```

Example: show the default NixOS logo with a 30° Y‑axis tilt:

```sh
nfetch --once --rx 30
```

---

## Build options

The project uses a `Cargo.toml` / `flake.nix` setup. To build from source:

```sh
cargo build --release           # produces target/release/nfetch
```

The flake (`flake.nix`) can build and run the programme on NixOS:

```sh
nix build .
nix run . -- --once
```

---

Copyright (c) 2026 before-sys

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
