# qr_gen

Handy CLI QR code generator for URLs (or any string). **Zero dependencies** — the QR encoder
(Reed–Solomon, masking, all 40 versions), PNG writer and argument parser use only the Rust
standard library, so there is no third-party code in the supply chain.

## Build

```sh
cd qr_gen
cargo build --release
```

## Usage

```sh
qr_gen https://example.com                  # print to the terminal
qr_gen -o code.png https://example.com      # PNG (use -s to set pixels per module)
qr_gen -o code.svg -e H https://example.com # SVG with high error correction
echo https://example.com | qr_gen -         # read from stdin
qr_gen --limits                             # show the maximum input size
```

| Option | Meaning |
|---|---|
| `-e, --ecc <L\|M\|Q\|H>` | Error correction level (default `M`) |
| `-o, --output <FILE>` | Write `.svg` or `.png` instead of printing to the terminal |
| `-s, --scale <N>` | Pixels per module for PNG, 1–64 (default 8) |
| `--limits` | Print the maximum input size per ECC level |

## Input limits

Input is encoded as UTF-8 bytes (QR byte mode). It is checked before encoding and rejected
(exit code 1) if it is empty or larger than the largest QR code (version 40) can hold:

| ECC level | Max bytes |
|---|---|
| L (~7% recovery) | 2953 |
| M (~15%, default) | 2331 |
| Q (~25%) | 1663 |
| H (~30%) | 1273 |

Non-ASCII characters take 2–4 bytes each. Usage errors exit with code 2.
