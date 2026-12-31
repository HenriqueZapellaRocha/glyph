# Glyph architecture

Glyph turns a positioned document into output bytes. The shared representation is the **Glyph IR** (`glyph_core::ir::Document`), which can be serialized as JSON. It describes the final canvas and objects without requiring the engine to understand the format they came from or the format they will become.

```mermaid
flowchart LR
    source["HTML, ZPL, or another source"] --> frontend["Frontend: parse and resolve layout"]
    frontend --> ir["Glyph IR: Document"]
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

## Components and boundaries

| Component | Responsibility |
| --- | --- |
| Frontend | Interpret a source format, resolve its layout, and produce a Glyph `Document` plus any image assets. This is an extension point, not a crate or trait implemented in the workspace yet. |
| Glyph IR (`glyph-core`) | Define the format-independent document: a millimeter canvas, ordered layers, and positioned rectangles, lines, text, images, and barcodes. |
| Engine (`glyph-core`) | Validate shared IR invariants and supplied PNG assets, then pass a `ValidatedDocument` to the selected backend. It does not select output formats. |
| Backend | Implement `Backend::render` to turn a validated document into bytes for one output format. It owns format-specific conversions and can reject features it cannot represent. |
| Registry (`glyph-core`) | Find a backend by format name among crates linked into an application. This is a convenience for applications such as the CLI. |
| `glyph-cli` | Read Glyph JSON and PNG assets, select a linked backend with `--to`, call the engine, and write the result. |

The IR is a **document IR**, not a layout engine. A frontend must resolve source-specific concepts such as CSS layout, printer commands, or page coordinates before creating objects. The engine checks the resulting document; it does not decide where objects belong. Coordinates and dimensions are in millimeters. Layers draw from back to front in `layers` order, and objects in the same layer draw in `objects` order. An image object's `asset` is an ID; the PNG bytes are supplied separately through `ImageAssets`.

The IR's `version` field currently accepts `1`. Its object enum includes barcodes, but the current PDF and ZPL backends return an error for them. Shared validation does not imply that every backend supports every object or style. See [current format support](README.md#current-format-support).

## What a backend does

A backend is an output adapter. It receives an already validated document and emits bytes in its own format. For example, `glyph-backend-zpl` converts millimeters to printer dots and PNGs to monochrome `^GFA` graphics; `glyph-backend-pdf` builds PDF drawing operations and embeds an optional font. The engine knows only this contract:

```rust
pub trait Backend {
    fn render(&self, document: &ValidatedDocument) -> Result<Vec<u8>, BackendError>;
}
```

The application chooses the backend. `Engine::compile(document, &images, backend)` calls shared validation, then invokes `backend.render(&validated_document)`. Format-specific limitations and errors belong in the backend.
Registry lookup discovers backends linked when the application is built; it does not load crates dynamically at runtime.

### Add a backend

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

## What a frontend does

A frontend is an input adapter. It reads a source format and produces a Glyph `Document`, optionally with `ImageAssets`. For example, a future HTML frontend could calculate final positions, convert them to millimeters, and create `Text` and `Rectangle` objects. A ZPL frontend could interpret supported commands and produce the same IR. Neither frontend needs to know how PDF or ZPL output is generated.
The same format can have both a frontend and a backend: one reads it into the IR, while the other writes it from the IR. They are independent implementations.

There is currently **no frontend trait or source-format parser** in the workspace. The CLI accepts Glyph JSON directly through Serde; JSON deserialization is the present input path, not an HTML or ZPL frontend.

### Add a frontend

1. Put the parser and source-specific layout work in its own crate or application. Convert source coordinates, text layout, drawing order, and image references into the existing IR types in `glyph_core::ir`.
2. Build a `Document` with `version: 1`, a millimeter `Canvas`, layers, and positioned objects. Give each object an existing layer ID. Supply PNG bytes for every `Image::asset` ID in an `ImageAssets` map.
3. Choose an integration path: serialize the document as Glyph JSON and invoke the CLI with `--asset id=path`, or call `Engine::compile(document, &images, &backend)` from Rust. The latter also permits a backend selected through `backend_for(format)` if its crate is linked.
4. Test that source input maps to the intended IR, then test a complete conversion through at least one backend. Treat unsupported source features explicitly instead of silently assigning them an approximate meaning.

Keep source-specific fields and layout rules in the frontend. Add a field to the shared IR only when it expresses a document concept that backends can interpret independently of the source format.
