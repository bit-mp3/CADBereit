![CADBereit](docs/cadbereit.svg)

[Русский](README.md) · **English**

# CADBereit | MCP for AutoCAD

**Give an agent a DWG, ask it to check the plan, then compare the revised copy with the original.** CADBereit connects AutoCAD to Codex, Claude, Gemini CLI and other MCP clients. It runs locally and can also create new drawings, lay out sheets and export DWG, DXF and PDF files.

[**Download for Windows x64 · 0.5.0**](https://github.com/bit-mp3/CADBereit/releases/download/v0.5.0/CADBereit-Windows-x64-0.5.0.zip) · [Release notes and checksums](https://github.com/bit-mp3/CADBereit/releases/tag/v0.5.0) · [DWG review guide](docs/QUALITY.md#english) · [Sample drawing set](docs/samples/workshop.pdf)

## New in 0.5.0

| Task | What the agent gets |
| --- | --- |
| Read an existing plan | `understand_dwg` measures room outlines, compares areas with labels and identifies rooms on either side of an opening. It lists passages separately when there is no evidence of a door leaf. |
| Compare service routes | `trace_dwg` measures lines, arcs and polylines. It flags gaps, overlaps and closely spaced taps. Pass a second drawing as `baseline` to compare revisions. |
| Keep labels in position | `review_dwg` checks the DWG database and measures text in AutoCAD. When repairing a copy, it compensates for verified changes in justified text and rechecks the saved file. |
| Compare plots | `proof_dwg` plots selected paper layouts with AutoCAD and locates changed regions against a previous plot. |
| Check a service model | `verify_tgv` compares geometry with embedded heating, ventilation and district network data. For an ordinary DWG without this data, start with the first two tools. |

Reading DWG files requires the Windows package and .NET 8 x64. Native DWG repairs and plot comparisons require AutoCAD. The `--cad` profile loads its additional engine on demand. The MCP workflow runs without a browser.

## Start with an agent

1. Extract the entire ZIP. Run **`Start-EN.cmd`** and open `Workspace-EN` in your MCP client. For native AutoCAD checks and plots, use **`Review-DWG.cmd`** and `WorkspaceReview`.
2. Enable the `cadbereit` server. Put a copy of the drawing in that workspace as `plan.dwg`.
3. Try this request

> Inspect plan.dwg. List rooms, compare measured areas with labels and find gaps in the supply and return lines. Include the layer, coordinates and object handle for each finding. Report any gaps in coverage. Leave the file unchanged.

Recognition depends on the drawing structure. Check inferred boundaries and openings against the plan. Preview edits with `revise` and `dry_run=true`, save a new copy, then compare the plots. [Setup and examples](docs/QUALITY.md#english).

## Local Studio editor

Extract the entire ZIP and run `Studio-EN.cmd` or `CADBereit.exe --en`. Studio opens in your browser with a sample flange. The editor runs locally without an AI account.

| Task | How to start |
| --- | --- |
| Edit a drawing | Choose **Open**. Drag a grip or enter vertex coordinates. Press **L** to draw in model space, then **B** for a local block or **X** and **Y** for linear dimensions. |
| Repeat a part | Select geometry and press **R**. Preview a row, a rectangular grid or a circular array before placing it. |
| Draw a floor plan | Press **Shift+N**. Move a partition, add a door and check the areas. **Export → Full drawing set ZIP** bundles the plan, section, elevation and schedules. |
| Start a sketch | Press **N**, draw an outline and select it with a window. **K** turns it into a block, **B** opens the library and **E** edits geometry. |
| Connect an AI agent | Run `Start-EN.cmd` and open `Workspace-EN` in Codex, Claude Code, Gemini CLI or another MCP client. |

**DWG support** requires the .NET 8 x64 Runtime. Reading DWG files and creating new ones works without AutoCAD. To save supported edits to a copy of an existing DWG, run `Studio-AutoCAD-EN.cmd` with AutoCAD installed. This mode uses AutoCAD Core Console. Use trusted drawings only. The package includes everything needed for DXF and PDF.

## Try the examples

**Revise an existing drawing.** In the [mounting plate example](docs/REVISIONS.md#english), `inspect` lists the flange drawing's layers and blocks. Then `revise` adds a 160 × 120 mm plate, four block references and four dimensions. Preview the changes with a dry run. The command stops if the source file has changed since inspection.

**Update a floor plan.** Connect an agent and ask it to modify the [office](examples/room-en.ap).

> Widen the office to 7200 mm. Keep the window centred. Update the floor area, plan and both sections. Export a DWG and a PDF.

The area changes from 24 to 28.8 m². The window, dimensions and sections update from the same model. For multiple rooms, try the [floor editor](docs/STUDIO.md#floor-editor) and the [sample project](examples/floor-studio.ap).

## Sample drawings

The [workshop set](docs/samples/workshop.pdf) has four A3 layouts. All plans share the same walls, openings and partitions. Detail views show the same editable blocks and dimensions at a larger scale.

[Download DWG](https://raw.githubusercontent.com/bit-mp3/CADBereit/main/docs/samples/workshop.dwg) · [View PDF](docs/samples/workshop.pdf) · [Base plan](examples/workshop-plan.ap) · [Build the sheets](docs/PRINT.md)

[Water and drainage](docs/samples/water.pdf) · [Airflow](docs/samples/airflow.pdf) · [Office in English](docs/samples/room-en.pdf)

## Agent profiles and sample output

Run `Demo-EN.cmd` to build a sample set in `Workspace-EN/issue`. The generated profiles enable `draw`, `check`, `autofix`, `preview` and `batch`.

DWG and DXF use locally installed GOST B Italic and GOST 2.304 type A on Windows, with Arial as a fallback. The GOST fonts are separate. The built-in PDF exporter uses DejaVu Sans. [Sheet settings](docs/SHEETS.md).

| Client | File in Workspace-EN |
| --- | --- |
| Codex | `.codex/config.toml` |
| Claude Code, Claude Desktop | `.mcp.json`, `Profiles/claude_desktop_config.json` |
| Gemini CLI, Cursor | `.gemini/settings.json`, `.cursor/mcp.json` |
| GitHub Copilot in VS Code | `Profiles/vscode/mcp.json` |
| OpenCode, other stdio clients | `opencode.json`, `Profiles/launch.json` |

The core tools are `eval`, `inspect`, `tx`, `export` and `revise`. Try a dry run before changing a model, check its revision, and use a new output directory for each issue. See the [English agent guide](agents/skills/cadbereit/SKILL.en.md).

CADBereit writes files locally. A connected AI service may receive your brief, drawing data and tool results. Check its privacy settings before opening confidential files.

## Languages

Use `cadbereit --lang en --help` for English or `cadbereit --lang ru --help` for Russian. Russian is the default. Set `CADBEREIT_LANG=en` for a process, or use `--lang en` with the CLI and the local HTTP server. The language option controls help, agent instructions and tool descriptions. Some engine diagnostics and technical guides are still in Russian.

Drawing labels belong to the project. Apply [the English drawing style](styles/en-arch.json) to the office example and save the snapshot to preserve its sheet labels across sessions. Switching the interface language leaves existing drawing text intact.

## Build and create your first drawing

Use a Rust toolchain supporting edition 2024 and Cargo. From the project root, run these commands in Bash or PowerShell 7. On Windows, add `.exe` to the executable path if needed.

```sh
cargo build --locked --release -p cadbereit
./target/release/cadbereit --lang en doctor --brief
./target/release/cadbereit --lang en setup --workspace Workspace-EN
./target/release/cadbereit eval examples/room-en.ap --style styles/en-arch.json --out run/office.aproj
./target/release/cadbereit eval run/office.aproj --set W=7200 --out run/wide.aproj
./target/release/cadbereit inspect run/wide.aproj --id room1 --query area
./target/release/cadbereit issue run/wide.aproj --dir run/office
```

Open `run/office/sheets.pdf` and `run/office/model.dxf`. On Windows the build produces cadbereit.exe.

## Optional CAD integrations

* Build the DWG adapter with the .NET 8 SDK using `dotnet publish adapters/dwg/CADBereitDwg.csproj -c Release -o target/release/dwg`. Verify it with `cadbereit doctor --dwg`.
* Live COM control through the `autocad` tool requires Windows x64 and a running AutoCAD instance. Build the [adapter](adapters/autocad/CADBereitAcad.csproj) into `target/release/autocad`. See [editing operations](schemas/autocad-operations.en.md). Use copies of drawings and a separate AutoCAD session for batch work. Only grant trusted clients access to active documents outside the workspace.
* The optional [CAD extension](docs/CAD.md) provides search and invocation of 248 AutoCAD MCP Pro 1.7.0 commands through `--cad`. Use `--cad-full` for individual tools. Live application control also requires `--cad-com`. The extension has separate [Python dependencies](adapters/cad/requirements.txt).
* For a local REST or Streamable HTTP client, see the [OpenAPI document](api/openapi.json) and [Python example](api/example.py).

The public library includes 13 training blocks and three title block forms. The airflow example uses supplied flow rates. Verify calculations, dimensions and drawing standards for your specific project.

[AutoCAD MCP Pro 1.7.0](https://github.com/U-C4N/Autocad-MCP) · Umutcan Edizsalan · [MIT](adapters/cad/LICENSE)

## Tests

```sh
cargo test --locked --workspace
python tests/stdio.py ./target/release/cadbereit
python tests/selection.py ./target/release/cadbereit
python tests/language.py ./target/release/cadbereit
python tests/reference.py ./target/release/cadbereit
python tests/revision.py ./target/release/cadbereit
python tests/revise_mcp.py ./target/release/cadbereit
node tests/edits.mjs
node tests/pattern.mjs
node tests/sketch.mjs
node tests/symbols.mjs
node tests/snap.mjs
node tests/construction.mjs
node tests/reuse.mjs
node tests/studio.mjs ./target/release/cadbereit
```

These checks use Python 3.11+ and Node.js 22+. See the [editor guide](docs/STUDIO.md#english), the [drawing review and revision API](docs/REFERENCE.md#english-quick-reference) and [Windows build instructions](docs/BUILD.md#english).

## Support and licensing

CADBereit has no paid features or subscription. Financial support is voluntary. Third-party CAD applications and AI services have their own terms.

A license for CADBereit's own code has not been selected. See the [third-party notices](docs/THIRD_PARTY.md) for bundled components.
