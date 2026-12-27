# mcp/colouring

`colouring_work` (`docs/MCP.md`, step 6): a student's colouring (Movers)
drawn as a PNG, the strokes under the line art as the student saw it, with
the key's guidance (`ColourTask.key`), the palette, the mark now and counts.
Claude Code looks at it and marks each point of the key by the owner's
rules; the mark goes through `set_mark` in `apply_changes`. This tool
marks nothing.

| Item | Where | What it does |
|---|---|---|
| `run`, `Params` | `mod.rs` | Reads the work (`student_work::read`), finds the colouring item and its line art (`exam_assets`, PNG only), draws on a blocking thread and answers with a text block (the JSON) and an image block. No `structuredContent`: Claude Code drops the images of a result that has it. A colour not in the palette comes fenced. A line art it cannot read, or an answer the page could not have saved, is said in `problem`, the guidance still given. |
| `parse`, `Colouring`, `Stroke` | `draw.rs` | The answer `{"w","h","strokes":[{"colour","points"}]}` (`web/src/exam/items/strokes.ts`); blank is nothing drawn. |
| `draw`, `Drawn`, `Ink` | `draw.rs` | tiny-skia: white, the strokes in order (round caps and joins, 4.5 % of the width, the eraser paints white), the line art stretched over `w × h` and multiplied, as `PictureStage.tsx`; longest side at most 1568 px. The counts: a second canvas holds each pixel's colour number (no smoothing), so later strokes and the eraser take ink away; "outside" is ink on pixels reached from the edge without crossing a line (darker than a light grey). Tested in `draw_tests.rs`. |
| `rgb`, `ERASER` | `colours.rs` | A colour as the browser reads it: the 148 CSS names (generated from the CSS Color 4 table), `#rgb`, `#rrggbb`, the pen `ink`; `None` for the eraser and for what a browser would not draw. |
