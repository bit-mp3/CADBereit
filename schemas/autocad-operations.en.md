# Editing DWG entities

For `action="edit"`, supply an `operations` array with 1 to 256 operations. Run `scan` on the source file to get the entity handles and current values. Check the drawing units. Include `source_sha256` from the scan and test the entire batch with `dry_run=true`. To save the result, specify a new file in `out`.

The adapter runs the operations in order on a separate copy. If any operation fails, the batch stops without issuing the drawing. Each entry in `changes` contains an `op` and a `handle`. For `copy`, the handle identifies the copy and `source_handle` identifies the original.

## Publishing sheets

For Form 3 title blocks, supply `action="sheets"`, `drawing` and a `book` object. Set `book.mode` to `create` to add title blocks to prepared layouts, `update` to fill existing AP_STAMP_F3 blocks or `check` to verify the sheets without editing them. In `book.pages`, supply a `layout` name and optional `fields` for each sheet. Common attributes go in `book.shared`.

For `create` and `update`, test with `dry_run=true` before supplying a new `out` path and an optional `pdf` path. For `check`, omit both `out` and `dry_run`. Include `source_sha256` from `scan`. The following example checks a sheet number and plots one page.

```json
{"action":"sheets","drawing":"input/album.dwg","book":{"mode":"check","pages":[{"layout":"Plan","fields":{"NUMBER":"01"}}]},"pdf":"issue/proof.pdf"}
```

Sheet operations require Python with pywin32. PDF output also requires pypdf. See docs/AUTOCAD-EDIT.md for details.

## Sample operations array

```json
[
  {"op":"create_layer","name":"HVAC-Edits","color":3},
  {"op":"line","layer":"HVAC-Edits","start":[1200,650],"end":[2400,650]},
  {"op":"dimension","layer":"HVAC-Edits","start":[1200,650],"end":[2400,650],"at":[1800,300],"factor":20},
  {"op":"text","layer":"HVAC-Edits","at":[1200,700],"height":100,"value":"Supply P1"}
]
```

## Editing an existing entity

Each operation below requires a `handle` string of 1 to 16 hexadecimal digits. The entity must belong directly to model space or a paper space layout.

| op | Other fields | Result |
| --- | --- | --- |
| `set_text` | `old`, `value` | Replaces the entire TEXT or MTEXT content if it exactly matches `old`. Include the original MTEXT formatting in `old`. |
| `set_text_height` | `height` | Sets a positive TEXT or MTEXT height. |
| `set_dimension_text` | `old`, `value` | Changes a dimension text override if it exactly matches `old`. Use `L=<>` to add a prefix while preserving the measured value. An empty `value` clears the override. |
| `set_attribute` | `tag`, `old`, `value` | Updates one editable attribute on a block reference. Supply the reference handle and a unique tag. |
| `move` | `delta` | Moves the entity by a displacement vector. |
| `copy` | `delta` | Creates a displaced copy in the same space. |
| `rotate` | `base`, `degrees` | Rotates the entity around the base point by the given angle in degrees. |
| `scale` | `base`, `factor` | Scales uniformly by a factor from 0.000001 to 1000000. |
| `set_layer` | `layer` | Moves the entity to an existing layer. |
| `set_color` | `color` | Sets an ACI color from 1 to 255 or 256 for ByLayer. |
| `set_line` | `start`, `end` | Sets both endpoints of a LINE. |
| `set_polyline` | `points`, optional `closed` | Replaces all LWPOLYLINE vertices and preserves elevation. Omit `closed` to retain the original closure. The vertex rules for `polyline` apply. Only horizontal polylines with a +Z normal and no arcs, width or thickness are supported. |
| `set_radius` | `radius` | Changes the radius of a CIRCLE or ARC. |
| `delete` | | Deletes the entity from the output copy. |

## Creating a layer or geometry

`create_layer` accepts a `name` and an optional `color` from 1 to 255. An existing layer with the same name causes an error.

Supply `layer` for each new entity. The optional fields are `layout` (defaults to `Model`) and `color`. The layer and layout must already exist when the operation runs.

| op | Fields |
| --- | --- |
| `line` | Distinct points `start` and `end`. |
| `circle` | A `center` point and a positive `radius`. |
| `arc` | A `center` point, a positive `radius` and distinct directions `start_degrees` and `end_degrees`. The arc runs counterclockwise. |
| `dimension` | Distinct `start` and `end` points for an aligned dimension. Place `at` off the measured line to position the dimension line. All three points must share a Z elevation. Optional `factor` scales the annotation while preserving the measured distance. |
| `polyline` | Supply 2 to 4096 [x,y] pairs in `points`. A closed polyline (`closed=true`) needs at least 3 vertices. Omit the repeated starting point at the end. |
| `text` | The insertion point `at`, positive `height` and nonempty text `value`. Optional `degrees` sets rotation and `style` names a text style defined in the DWG. |
| `insert` | The insertion point `at` and local block name `block`. Optional `degrees` and `factor` set rotation and scale. |

Write points and vectors as `[x,y]` or `[x,y,z]`. Z defaults to zero. Coordinates use DWG units. The maximum absolute coordinate is 1000000000 and the maximum absolute angle is 360000 degrees. The edit adapter excludes arbitrary AutoCAD commands, loading external blocks and editing block definitions, viewports, external references or entities on locked layers. To change a repeated symbol, edit each required block reference separately.
