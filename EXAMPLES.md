# Wayfinder field card

This original monochrome design demonstrates the features that currently render in both the ZPL and PDF backends: ordered layers, filled and outlined rectangles, horizontal and vertical lines, a PNG image, white and black text, all four right-angle text rotations, and text blocks with left, center, and right alignment. It also uses top-left, baseline, and last-line-baseline text origins.

## Glyph IR JSON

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

## Generate ZPL and PDF

Run these commands from the repository root:

```sh
cargo run -p glyph-cli -- label.json --to zpl --output label.zpl --asset compass=docs/compass-mark.png
cargo run -p glyph-cli -- label.json --to pdf --output label.pdf --asset compass=docs/compass-mark.png
```

## ZPL result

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

## PDF result

[Open the generated PDF](docs/wayfinder.pdf). The preview below was rendered from that PDF.

![Wayfinder PDF preview](docs/wayfinder-preview.png)

The embedded Archivo Narrow Bold font is an open substitute for the Zebra font. Exact glyph shapes can differ between the two outputs. Barcodes and PDF justified text currently return explicit errors, so they are outside this working example.
