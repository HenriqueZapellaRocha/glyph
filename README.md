# Glyph

![Glyph logo in orange on a beige background](docs/glyph-logo.png)

Glyph converts supported inputs into a positioned intermediate representation and renders that document through independent backends.

## Workspace

| Crate | Responsibility |
| --- | --- |
| `glyph-core` | Glyph IR, shared validation, backend contract and registration |
| `glyph-backend-zpl` | ZPL output |
| `glyph-backend-pdf` | PDF output |
| `glyph-frontend-zpl` | ZPL input and conversion to Glyph IR |
| `glyph-cli` | JSON or ZPL input, image assets, format selection and file output |

Backends depend on `glyph-core` and register themselves with `inventory`. The CLI links the official backends and selects one by its registered format name. The engine receives only a `Backend` implementation.

## Glyph architecture

Glyph turns a positioned document into output bytes. The shared representation is the **Glyph IR** (`glyph_core::ir::Document`), which can be serialized as JSON. It describes the final canvas and objects without requiring the engine to understand the format they came from or the format they will become.

```mermaid
flowchart LR
    zpl["ZPL input"] --> cli
    cli --> frontend["glyph-frontend-zpl: parse ZPL"]
    frontend --> ir["Glyph IR: Document"]
    future["HTML or another source"] --> planned["Future frontend: resolve layout"]
    planned --> ir
    json["Glyph JSON"] --> cli["glyph-cli: deserialize JSON"]
    cli --> ir
    assets["PNG image assets"] --> engine["Engine::compile: validate document and assets"]
    ir --> engine
    cli --> lookup["backend_for(format): select linked backend"]
    lookup --> backend["Backend::render"]
    engine --> backend
    backend --> output["PDF, ZPL, or another output"]
```

The arrows from the CLI show the current executable path. A Rust application can also construct a `Document`, choose a backend instance, and call `Engine::compile` directly; it does not need the CLI or the registry.

### Components and boundaries

| Component | Responsibility |
| --- | --- |
| Frontend | Interpret a source format and produce a Glyph `Document` plus any image assets. `glyph-frontend-zpl` implements this for a supported ZPL subset; there is no shared frontend trait yet. |
| Glyph IR (`glyph-core`) | Define the format-independent document: a millimeter canvas, ordered layers, and positioned rectangles, lines, text, images, and barcodes. |
| Engine (`glyph-core`) | Validate shared IR invariants and supplied PNG assets, then pass a `ValidatedDocument` to the selected backend. It does not select output formats. |
| Backend | Implement `Backend::render` to turn a validated document into bytes for one output format. It owns format-specific conversions and can reject features it cannot represent. |
| Registry (`glyph-core`) | Find a backend by format name among crates linked into an application. This is a convenience for applications such as the CLI. |
| `glyph-cli` | Read Glyph JSON or ZPL and PNG assets, select a linked backend with `--to`, call the engine, and write the result. |

The IR is a **document IR**, not a layout engine. A frontend must resolve source-specific concepts such as CSS layout, printer commands, or page coordinates before creating objects. The engine checks the resulting document; it does not decide where objects belong. Coordinates and dimensions are in millimeters. Layers draw from back to front in `layers` order, and objects in the same layer draw in `objects` order. An image object's `asset` is an ID; the PNG bytes are supplied separately through `ImageAssets`.

The IR's `version` field currently accepts `1`. Its object enum includes barcodes, but the current PDF and ZPL backends return an error for them. Shared validation does not imply that every backend supports every object or style. See [current format support](#current-format-support).

### What a backend does

A backend is an output adapter. It receives an already validated document and emits bytes in its own format. For example, `glyph-backend-zpl` converts millimeters to printer dots and PNGs to monochrome `^GFA` graphics; `glyph-backend-pdf` builds PDF drawing operations and embeds an optional font. The engine knows only this contract:

```rust
pub trait Backend {
    fn render(&self, document: &ValidatedDocument) -> Result<Vec<u8>, BackendError>;
}
```

The application chooses the backend. `Engine::compile(document, &images, backend)` calls shared validation, then invokes `backend.render(&validated_document)`. Format-specific limitations and errors belong in the backend.

Registry lookup discovers backends linked when the application is built; it does not load crates dynamically at runtime.

#### Add a backend

1. Create a crate such as `crates/glyph-backend-svg`, add it to the workspace, and depend on `glyph-core`. Add `inventory = "0.3"` if the application should select it by name.
2. Implement `glyph_core::engine::Backend`. Iterate through `scene.layers()` and `scene.objects_in_layer(layer)` to preserve drawing order. Use `scene.document()` for the canvas and `scene.image_bytes(image)` for supplied PNG data. Return `BackendError` for unsupported features or failed conversion.
3. Register a factory if you want lookup by format name. This is a skeleton; replace `todo!()` with the format's rendering logic:

   ```rust
   use glyph_core::engine::{Backend, BackendError, ValidatedDocument};

   pub struct SvgBackend;

   impl Backend for SvgBackend {
       fn render(&self, scene: &ValidatedDocument<'_>) -> Result<Vec<u8>, BackendError> {
           // Convert scene into SVG and return its UTF-8 bytes.
           todo!()
       }
   }

   inventory::submit! {
       glyph_core::registry::BackendRegistration {
           format: "svg",
           create: || Box::new(SvgBackend),
       }
   }
   ```

4. Link the new crate in the executable that needs it, for example with `use glyph_backend_svg as _;` in `glyph-cli`, and add the crate to that executable's dependencies. A registry entry in an unlinked crate is unavailable at runtime. The CLI currently links only PDF and ZPL; its usage text also needs updating if you add a format there.
5. Add tests for drawing order, unit conversion, images, unsupported features, and the executable's format lookup. The [existing backends](crates/) show how they handle these cases.

If the caller already has a backend instance, registration is optional: pass `&SvgBackend` directly to `Engine::compile`.

### What a frontend does

A frontend is an input adapter. It reads a source format and produces a Glyph `Document`, optionally with `ImageAssets`. The ZPL frontend converts supported printer commands and bitmap graphics into positioned objects and PNG assets. A future HTML frontend could calculate final positions, convert them to millimeters, and create the same IR types. Neither frontend needs to know how PDF or ZPL output is generated.

The same format can have both a frontend and a backend: one reads it into the IR, while the other writes it from the IR. They are independent implementations.

The CLI reads Glyph JSON directly through Serde by default. With `--from zpl`, it uses `glyph-frontend-zpl`. A Rust caller can use `ZplFrontend::parse` directly; no shared frontend trait is required.

#### Add a frontend

1. Put the parser and source-specific layout work in its own crate or application. Convert source coordinates, text layout, drawing order, and image references into the existing IR types in `glyph_core::ir`.
2. Build a `Document` with `version: 1`, a millimeter `Canvas`, layers, and positioned objects. Give each object an existing layer ID. Supply PNG bytes for every `Image::asset` ID in an `ImageAssets` map.
3. Choose an integration path: serialize the document as Glyph JSON and invoke the CLI with `--asset id=path`, or call `Engine::compile(document, &images, &backend)` from Rust. The latter also permits a backend selected through `backend_for(format)` if its crate is linked.
4. Test that source input maps to the intended IR, then test a complete conversion through at least one backend. Treat unsupported source features explicitly instead of silently assigning them an approximate meaning.

Keep source-specific fields and layout rules in the frontend. Add a field to the shared IR only when it expresses a document concept that backends can interpret independently of the source format.

## Example: Wayfinder field card

This original monochrome design demonstrates the features that currently render in both the ZPL and PDF backends: ordered layers, filled and outlined rectangles, horizontal and vertical lines, a PNG image, white and black text, all four right-angle text rotations, and text blocks with left, center, and right alignment. It also uses top-left, baseline, and last-line-baseline text origins.

### Glyph IR JSON

The complete source is also available as [label.json](label.json). The `compass` asset refers to [compass-mark.png](docs/compass-mark.png).

```json
{
  "version": 1,
  "canvas": { "width": 100, "height": 60, "unit": "mm" },
  "layers": [
    { "id": "base" },
    { "id": "art" },
    { "id": "copy" },
    { "id": "details" }
  ],
  "objects": [
    {
      "type": "rectangle",
      "layer": "base",
      "x": 0, "y": 0, "width": 100, "height": 15,
      "fill": "#000000"
    },
    {
      "type": "rectangle",
      "layer": "base",
      "x": 4, "y": 18, "width": 92, "height": 38,
      "stroke": { "color": "#000000", "width": 0.5 }
    },
    {
      "type": "rectangle",
      "layer": "base",
      "x": 6, "y": 20, "width": 26, "height": 27,
      "fill": "#FFFFFF",
      "stroke": { "color": "#000000", "width": 0.35 }
    },
    {
      "type": "line",
      "layer": "base",
      "x1": 36, "y1": 20, "x2": 36, "y2": 54,
      "stroke": { "color": "#000000", "width": 0.4 }
    },
    {
      "type": "line",
      "layer": "base",
      "x1": 42, "y1": 30, "x2": 91, "y2": 30,
      "stroke": { "color": "#000000", "width": 0.35 }
    },
    {
      "type": "line",
      "layer": "base",
      "x1": 42, "y1": 48, "x2": 91, "y2": 48,
      "stroke": { "color": "#000000", "width": 0.35 }
    },
    {
      "type": "image",
      "layer": "art",
      "x": 8, "y": 22, "width": 22, "height": 22,
      "asset": "compass"
    },
    {
      "type": "text",
      "layer": "copy",
      "x": 7, "y": 3, "width": 86, "height": 7,
      "value": "WAYFINDER / 07", "fontSize": 5.5, "color": "#FFFFFF",
      "layout": {
        "origin": "top_left", "rotationDegrees": 0,
        "fontFace": "sans_bold_condensed"
      }
    },
    {
      "type": "text",
      "layer": "copy",
      "x": 42, "y": 21, "width": 49, "height": 6,
      "value": "FIELD CARD", "fontSize": 4.8, "color": "#000000",
      "layout": {
        "origin": "top_left", "rotationDegrees": 0,
        "fontFace": "sans_bold_condensed", "fontWidth": 4.4,
        "block": { "maxLines": 1, "lineSpacing": 0, "align": "center" }
      }
    },
    {
      "type": "text",
      "layer": "copy",
      "x": 42, "y": 33, "width": 49, "height": 5,
      "value": "MONO / 203 DPI", "fontSize": 3.4, "color": "#000000",
      "layout": {
        "origin": "top_left", "rotationDegrees": 0,
        "fontFace": "sans_bold_condensed",
        "block": { "maxLines": 1, "lineSpacing": 0, "align": "left" }
      }
    },
    {
      "type": "text",
      "layer": "copy",
      "x": 42, "y": 45, "width": 25, "height": 4,
      "value": "SERIES\n07", "fontSize": 3, "color": "#000000",
      "layout": {
        "origin": "last_line_baseline", "rotationDegrees": 0,
        "fontFace": "sans_bold_condensed",
        "block": { "maxLines": 2, "lineSpacing": 0.5, "align": "left" }
      }
    },
    {
      "type": "text",
      "layer": "copy",
      "x": 68, "y": 40, "width": 23, "height": 4,
      "value": "PRINT READY", "fontSize": 3, "color": "#000000",
      "layout": {
        "origin": "top_left", "rotationDegrees": 0,
        "fontFace": "sans_bold_condensed",
        "block": { "maxLines": 1, "lineSpacing": 0, "align": "right" }
      }
    },
    {
      "type": "text",
      "layer": "details",
      "x": 42, "y": 51, "width": 35, "height": 3,
      "value": "GLYPH IR / V1", "fontSize": 2.7, "color": "#000000"
    },
    {
      "type": "text",
      "layer": "details",
      "x": 31, "y": 43, "width": 17, "height": 2.5,
      "value": "NORTH", "fontSize": 2.5, "color": "#000000",
      "layout": {
        "origin": "baseline", "rotationDegrees": 270,
        "fontFace": "sans_bold_condensed"
      }
    },
    {
      "type": "text",
      "layer": "details",
      "x": 11, "y": 44, "width": 3, "height": 2.5,
      "value": "E", "fontSize": 2.5, "color": "#000000",
      "layout": { "origin": "baseline", "rotationDegrees": 90 }
    },
    {
      "type": "text",
      "layer": "details",
      "x": 25, "y": 44, "width": 3, "height": 2.5,
      "value": "SOUTH", "fontSize": 2.5, "color": "#000000",
      "layout": { "origin": "baseline", "rotationDegrees": 180 }
    }
  ]
}
```

### Generate ZPL and PDF

Run these commands from the repository root:

```sh
cargo run -p glyph-cli -- label.json --to zpl --output label.zpl --asset compass=docs/compass-mark.png
cargo run -p glyph-cli -- label.json --to pdf --output label.pdf --asset compass=docs/compass-mark.png
```

### ZPL result

[Open the complete generated ZPL](docs/wayfinder.zpl). The excerpt below shortens the bitmap data from `^GFA`; the linked file contains the full printer-ready output.

```zpl
^XA
^CI28
^PW800
^LL480
^FO0,0^GB800,120,120,B^FS
^FO32,144^GB736,304,4,B^FS
^FO48,160^GB208,216,208,W^FS
^FO48,160^GB208,216,3,B^FS
^FO288,160^GB3,272,3,B^FS
^FO336,240^GB392,3,3,B^FS
^FO336,384^GB392,3,3,B^FS
^FO64,176^GFA,...  (bitmap payload; see the complete ZPL file)
^FO56,24^A0N,44,44^FR^FH_^FD_57_41_59_46_49_4E_44_45_52_20_2F_20_30_37^FS
^FO336,168^A0N,38,35^FB392,1,0,C,0^FH_^FD_46_49_45_4C_44_20_43_41_52_44^FS
^FO336,264^A0N,27,27^FB392,1,0,L,0^FH_^FD_4D_4F_4E_4F_20_2F_20_32_30_33_20_44_50_49^FS
^FT336,360^A0N,24,24^FB200,2,4,L,0^FH_^FD_53_45_52_49_45_53\&_30_37^FS
^FO544,320^A0N,24,24^FB184,1,0,R,0^FH_^FD_50_52_49_4E_54_20_52_45_41_44_59^FS
^FO336,408^A0N,22,22^FB280,1,0,L,0^FH_^FD_47_4C_59_50_48_20_49_52_20_2F_20_56_31^FS
^FT248,344^A0B,20,20^FH_^FD_4E_4F_52_54_48^FS
^FT88,352^A0R,20,20^FH_^FD_45^FS
^FT200,352^A0I,20,20^FH_^FD_53_4F_55_54_48^FS
^XZ
```

### PDF result

[Open the generated PDF](docs/wayfinder.pdf). The preview below was rendered from that PDF.

![Wayfinder PDF preview](docs/wayfinder-preview.png)

The embedded Archivo Narrow Bold font is an open substitute for the Zebra font. Exact glyph shapes can differ between the two outputs. Barcodes and PDF justified text currently return explicit errors, so they are outside this working example.

## Read ZPL into Glyph

The CLI accepts ZPL input with `--from zpl`. This converts supported commands into the Glyph IR before invoking the selected backend. For example, convert the ZPL output above into a PDF:

```sh
cargo run -p glyph-cli -- docs/wayfinder.zpl --from zpl --to pdf --output converted.pdf
```

Input coordinates use 8 dots per millimeter by default. For another printer density, pass `--dots-per-mm <number>` with `--from zpl`. The frontend creates PNG assets from uncompressed hexadecimal `^GFA` fields, so this command does not need `--asset` for graphics embedded in the ZPL.

The initial parser accepts `^XA`, `^XZ`, `^PW`, `^LL`, `^CI28`, `^FO`, `^FT`, `^GB`, `^A0`, `^FB`, `^FR`, `^FH_`, `^FD`, `^FS`, and uncompressed `^GFA`. It also accepts `^FX` comments and the printer settings `^MMT`, `^PQ` for one copy, `^LH0,0`, `^LT0`, and `^LS0`. Other commands return an error. ZPL objects become a single IR layer in source order; source layers and the exact original font cannot be recovered from printer commands. `^FR` is supported only for unrotated top-left text over a preceding black rectangle that covers the field; other reverse-print layouts return an error because the IR cannot reproduce their effect yet.

## Current format support

Both backends produce rectangles, lines, text and PNG images. ZPL converts PNG images to monochrome `^GFA` graphics, supports black and white colors and horizontal or vertical lines, and uses 8 dots per millimeter by default. White ZPL text uses reverse printing over a dark background. ZPL supports the IR's baseline and last-line-baseline text origins, right-angle rotation, separate font width and text block options. PDF supports the same text origins and right-angle rotations, separate font width, explicit lines and left, center or right block alignment. Text with `layout.fontFace: "sans_bold_condensed"` uses ZPL font 0 and embeds Archivo Narrow Bold in PDF. Other PDF text uses built-in Helvetica. PDF justified text and barcodes return explicit errors.

## Verification

Run unit and CLI integration tests with `cargo test --workspace`. Run static checks with `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`.

## License

Glyph is licensed under [MIT](LICENSE). The bundled Archivo Narrow font is distributed under its [SIL Open Font License](crates/glyph-backend-pdf/assets/OFL.txt).
