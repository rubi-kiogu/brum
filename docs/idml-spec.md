# IDML open and export: design spec (implemented for the Layout studio: see `layout.idml.*` in docs/mcp.md)

Status: spec only. Written from the open IDML specification (a zip of XML), not from any product. Nothing here is built or verified.

## Package layout (what we read and write)
- `mimetype` (`application/vnd.adobe.indesign-idml-package`, stored first, uncompressed), `META-INF/container.xml`.
- `designmap.xml`: lists spreads, master spreads, stories, resources, layers (`Layer`), `Section`.
- `Spreads/Spread_*.xml`: `Spread` > `Page` (GeometricBounds, ItemTransform, Name) and page items: `Rectangle`, `Oval`, `Polygon`, `GraphicLine`, `TextFrame`, `Group`, with `PathGeometry` > `GeometryPathType` > `PathPointArray` > `PathPointType` (Anchor, LeftDirection, RightDirection).
- `Stories/Story_*.xml`: `ParagraphStyleRange` > `CharacterStyleRange` > `Content` / `Br`.
- `Resources/Graphic.xml` (Color, Swatch, Gradient, Tint), `Resources/Styles.xml` (ParagraphStyle, CharacterStyle, ObjectStyle), `Resources/Fonts.xml`, `Resources/Preferences.xml`.
- `MasterSpreads/MasterSpread_*.xml`.

## Mapping IDML to Brum (import)
| IDML | Brum |
|---|---|
| Spread/Page | one artboard per Page, spreads side by side 36 pt apart (as the Affinity importer does); page size from GeometricBounds |
| Layer | document layer (name, visible, locked) |
| Rectangle/Oval/Polygon/GraphicLine | `NodeKind::Path` from PathPointArray (bezier from Anchor + directions), FillRule NonZero, ItemTransform as affine |
| Fill/Stroke colour, StrokeWeight | `Appearance` fill and stroke layers; swatches RGB/CMYK/spot from Graphic.xml |
| Group | `NodeKind::Group` |
| TextFrame + its Story | `NodeKind::Text` with `TextKind::Area` frame; runs per CharacterStyleRange (font, size, colour, tracking), `ParaStyle` per ParagraphStyleRange (justify, indents) |
| Placed images (`Image`/`Link`) | linked image if file resolves, else placeholder with warning |
| Styles | applied as direct formatting; named styles not preserved until stage 5 |

## Mapping Brum to IDML (export)
Pages from artboards (one Spread per artboard, single page); layers to `Layer`; paths to `Polygon` with PathGeometry (curves exact, compound paths as multiple GeometryPathType); fills/strokes as Color swatches in Graphic.xml (RGB/CMYK); point type and area type as `TextFrame` + Story with one CharacterStyleRange per run; groups as `Group`; raster images embedded as linked/embedded `Image`.

## Dropped or approximated (must appear in the result's warnings)
- Gradients mesh, live effects, blends, opacity masks, live paint, symbols, brushes, envelopes: flattened to paths or dropped (export).
- Linked/threaded text frames, master pages, sections, page numbering, tables, footnotes, hyperlinks, anchored objects, text wrap, baseline grid: not represented until stage 5 (layout); import keeps text unthreaded in a single frame per story and flattens masters onto pages with a warning.
- Paragraph/character/object style definitions and conditional text: direct formatting only.
- Fonts not installed: fallback with warning (existing fonts substitution warning).
- InDesign's `.indd` is closed and out of scope.

## Wiring points (when built)
1. `crates/engine/src/cmd/fileio/formats.rs`: new `Format` id `idml`, ext `idml`, mime `application/vnd.adobe.indesign-idml-package`, read and write true, options list.
2. New `crates/engine/src/cmd/fileio/idml.rs` (+ `idml/` submodules): `import(bytes) -> Result<(Document, Vec<String>)>` using `zip::Archive`; `encode(doc, p, use_artboards) -> Result<Encoded>` using `zip::store`.
3. `load.rs`: dispatch `"idml" => ...` next to `"hpgl"`; add magic detection (zip with `designmap.xml`).
4. `encode.rs`: dispatch in `encode_all_of`, add to the `matches!` list for font-substitution warnings.
5. `commands.rs`: extend the `document.open`, `document.export` and `file.exportAs` doc strings; `formats.rs` extension lists (OPEN_EXTS, PLACE_EXTS, export filters).
6. File menu entries and English keys in `crates/ui-egui/src/menus.rs` (owned by the stage 2 session).
7. Limits: cap zip entries, XML size and depth like the other importers; no external entity resolution (XXE) in the XML parser.
8. Tests: hostile-input sweep entry (AGENTS.md rule 29) and synthetic fixtures only.
