![CADBereit](docs/cadbereit.svg)

[Русский](README.md) · **English**　 | 　[Download for Windows x64](https://github.com/bit-mp3/CADBereit/releases/download/v0.1.0/CADBereit-Windows-x64-0.1.0.zip) · [Sample DWG](https://raw.githubusercontent.com/bit-mp3/CADBereit/main/docs/samples/room-en.dwg) · [Workshop PDF](docs/samples/workshop.pdf)

# CADBereit for AutoCAD

**Turn a design brief into an editable DWG.** Connect Claude, Codex, Gemini or GitHub Copilot over MCP. Your agent reads the brief. CADBereit draws floor plans, sections and building services, adds dimensions and lays out the sheets.

> Widen the [office](examples/room-en.ap) to 7200 mm. Keep the window centred. Update the floor area, plan and both sections. Export a DWG and a PDF.

The area changes from 24 to 28.8 m². The window stays centred, and the dimensions and sections update from the same model.

**Two ways to work**

* **With AutoCAD open**, find objects, edit geometry, change text and block attributes on a copy of a DWG and reopen it to check the result.
* **Without AutoCAD**, generate new drawings from a script and export DWG, DXF and PDF. You can also run the script from the command line without AI.

## Sample drawings

The [workshop set](docs/samples/workshop.pdf) has four A3 layouts. All plans share the same walls, openings and partitions. Detail views show the same editable blocks and dimensions at a larger scale.

[Download DWG](https://raw.githubusercontent.com/bit-mp3/CADBereit/main/docs/samples/workshop.dwg) · [View PDF](docs/samples/workshop.pdf) · [Base plan](examples/workshop-plan.ap) · [Build the sheets](docs/PRINT.md)

[Water and drainage](docs/samples/water.pdf) · [Airflow](docs/samples/airflow.pdf) · [Office in English](docs/samples/room-en.pdf)

## Quick start on Windows

1. Extract the [Windows x64 package](https://github.com/bit-mp3/CADBereit/releases/download/v0.1.0/CADBereit-Windows-x64-0.1.0.zip) into a new writable directory.
2. Run `Start-EN.cmd` to create `Workspace-EN` with example models, instructions and MCP profiles.
3. Run `Demo-EN.cmd` and open `sheets.pdf` inside the new `Workspace-EN/issue/demo-*` directory. The model, DXF, sheet previews and a check report are saved alongside it.

**DWG export requires the .NET 8 x64 Runtime.** The Windows package includes the adapter. DXF, PDF and PNG generation runs locally without AutoCAD or an AI subscription. Editing an open AutoCAD document requires a separate integration.

DWG and DXF use locally installed GOST B Italic and GOST 2.304 type A on Windows, with Arial as a fallback. The GOST fonts are separate. The built-in PDF exporter uses DejaVu Sans. [Sheet settings](docs/SHEETS.md).

## Connect an agent

Open `Workspace-EN` with an MCP client and enable its `cadbereit` server. The agent reads the brief and writes the model. CADBereit runs the script and returns measurements, previews and drawing files.

> Load examples/room-en.ap using styles/en-arch.json. Set W to 7200 mm. Check the floor area, show the plan and both sections, then export the drawing set to issue/office01.

| Client | File in Workspace-EN |
| --- | --- |
| Codex | `.codex/config.toml` |
| Claude Code, Claude Desktop | `.mcp.json`, `Profiles/claude_desktop_config.json` |
| Gemini CLI, Cursor | `.gemini/settings.json`, `.cursor/mcp.json` |
| GitHub Copilot in VS Code | `Profiles/vscode/mcp.json` |
| OpenCode, other stdio clients | `opencode.json`, `Profiles/launch.json` |

The core tools are `eval`, `inspect`, `tx` and `export`. Try a dry run before changing a model, check its revision, and use a new output directory for each issue. See the [English agent guide](agents/skills/cadbereit/SKILL.en.md).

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
* The `--autocad` integration requires Windows x64 and a running AutoCAD instance. Build the [adapter](adapters/autocad/CADBereitAcad.csproj) into `target/release/autocad`. See [editing operations](schemas/autocad-operations.en.md). Use copies of drawings and a separate AutoCAD session for batch work. Only grant trusted clients access to active documents outside the workspace.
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
```

The Python checks above use Python 3.11 or later. [Release notes and verification files](https://github.com/bit-mp3/CADBereit/releases/tag/v0.1.0) describe what was tested.

## Support and licensing

CADBereit has no paid features or subscription. Financial support is voluntary. Third-party CAD applications and AI services have their own terms.

A license for CADBereit's own code has not been selected. See the [third-party notices](docs/THIRD_PARTY.md) for bundled components.
