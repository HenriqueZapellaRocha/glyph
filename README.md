# Glyph

Glyph compiles a positioned document from its JSON intermediate representation into an output format supplied by a backend.

## Workspace

| Crate | Responsibility |
| --- | --- |
| `glyph-core` | Glyph IR, shared validation, backend contract and registration |
| `glyph-backend-zpl` | ZPL output |
| `glyph-backend-pdf` | PDF output |
| `glyph-cli` | JSON input, image assets, format selection and file output |

Backends depend on `glyph-core` and register themselves with `inventory`. The CLI links the official backends and selects one by its registered format name. The engine receives only a `Backend` implementation.

See [Glyph architecture](ARCHITECTURE.md) for the data-flow diagram, the frontend and backend boundaries, and guides to adding new formats.

## Example: Wayfinder field card

The [complete example](EXAMPLES.md) shows the [Glyph IR JSON](label.json), the generated [ZPL](docs/wayfinder.zpl), and the generated [PDF](docs/wayfinder.pdf). It covers the features currently shared by both backends.

![Wayfinder field card rendered by the PDF backend](docs/wayfinder-preview.png)

Run it from the repository root:

```sh
cargo run -p glyph-cli -- label.json --to zpl --output label.zpl --asset compass=docs/compass-mark.png
cargo run -p glyph-cli -- label.json --to pdf --output label.pdf --asset compass=docs/compass-mark.png
```

For other `image` objects, pass each PNG file with `--asset id=path/to/image.png`.

## Current format support

Both backends produce rectangles, lines, text and PNG images. ZPL converts PNG images to monochrome `^GFA` graphics, supports black and white colors and horizontal or vertical lines, and uses 8 dots per millimeter by default. White ZPL text uses reverse printing over a dark background. ZPL supports the IR's baseline and last-line-baseline text origins, right-angle rotation, separate font width and text block options. PDF supports the same text origins and right-angle rotations, separate font width, explicit lines and left, center or right block alignment. Text with `layout.fontFace: "sans_bold_condensed"` uses ZPL font 0 and embeds Archivo Narrow Bold in PDF. Other PDF text uses built-in Helvetica. PDF justified text and barcodes return explicit errors.

## Verification

Run unit and CLI integration tests with `cargo test --workspace`. Run static checks with `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`.

## License

Glyph is licensed under [MIT](LICENSE). The bundled Archivo Narrow font is distributed under its [SIL Open Font License](crates/glyph-backend-pdf/assets/OFL.txt).
