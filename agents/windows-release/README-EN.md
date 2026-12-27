# CADBereit @VERSION@ for Windows x64

[Руководство на русском](README-RU.md)

Use `trace_dwg` for untagged DWG or DXF centerlines, with an optional `baseline` drawing to compare. For a room schedule, use `understand_dwg` with `section="rooms"`. [Examples](../../docs/QUALITY.md)

Run `Start-EN.cmd` and open `Workspace-EN` in your MCP client. Use `understand_dwg` for offline search, building features, networks and sheets. The five-room example is in `examples/wall-plan.ap`.

To check a drawing in AutoCAD run `Review-DWG.cmd` and open `WorkspaceReview`. Scan with `review_dwg`, use `repair` for a copy with verified text placement, then compare plots with `proof_dwg`. [Instructions and limitations](../../docs/QUALITY.md#english).

Use `verify_tgv` or run `cadbereit check-tgv house.dwg` from the drawing folder for annotated CADBereit projects. Check enclosed spaces, heating, exhaust, the riser diagram and the district network. The report lists affected floors when draft is insufficient. A file without an embedded schedule returns `unverified`.

## Open the editor

Extract the entire archive and run **`CADBereit.exe --en`** or double-click **`Studio-EN.cmd`**. The EXE closes its local server automatically after the last tab closes. The command script displays the local address and diagnostic messages.

Select a circle in the sample and press **R** to preview a row, grid or circular array. Press **L** in model space to draw. Use **B** for a local block and **X** or **Y** for dimensions. Launch `Studio-AutoCAD-EN.cmd` with AutoCAD installed to save a DWG copy. See the [revision example and MCP workflow](../../docs/REVISIONS.md#english).

Press **Shift+N** or choose Create and Floor plan. Adjust the partitions and openings, return to the model and build it. Select Export and Full drawing set ZIP for three sheets, model files, schedules and checksums. Studio indicates if the DWG adapter is unavailable and supplies the DXF package.

Press N for a blank sketch, V to select objects by window and K to make a block. Press B for the block library and E to modify a single item. Save APROJ to resume editing, DWG for AutoCAD and PDF for sheet review.

With AutoCAD installed, use **`Studio-AutoCAD-EN.cmd`** to save selected changes in a copy of an existing trusted DWG. Run `Studio-EN.cmd --check` to verify the viewer engine without opening the browser.

[Studio guide](../../docs/STUDIO.md#english) · [Drawing review and tables](../../docs/REFERENCE.md#english-quick-reference)

## Connect an agent

`Start-EN.cmd` enables layout checks and the `batch` tool. For AutoCAD plots follow the [setup guide](../../docs/QUALITY.md#english).

CADBereit turns a project script into plans, sections, dimensions and drawing sheets. Run it from PowerShell or connect a local MCP client. The drawing engine works offline. Your chosen AI client reads the files you attach and supplies the AI service.

## Choose a language and start

| Language | Set up | Four-sheet example | Working folder |
| --- | --- | --- | --- |
| English | `Start-EN.cmd` | `Demo-EN.cmd` | `Workspace-EN` |
| Russian (default) | `Start.cmd` | `Demo.cmd` | `Workspace` |

Keep the original launcher names. Each launcher selects its language from its filename. Both working folders can coexist with separate client profiles and output files. The workshop demo keeps its original Russian labels. The office example below uses English drawing text. Commands and project filenames are the same in both languages.

1. Extract the entire `CADBereit-Windows-x64-@VERSION@.zip` archive into a new permanent local folder where you can write files. Avoid `$`, `%` and braces in its path.
2. Use `trace_dwg` for untagged DWG or DXF centerlines, with an optional `baseline` drawing to compare. For a room schedule, use `understand_dwg` with `section="rooms"`. [Examples](../../docs/QUALITY.md)

Run `Start-EN.cmd`. It checks the installation and creates `Workspace-EN` with example projects, client profiles and three title block forms. The catalog contains 13 sample blocks. Put your project inputs in `Workspace-EN/input`.
3. Run `Demo-EN.cmd`. The workshop example produces four sheets covering a plan, a section, ventilation, an axonometric view and utility networks. Open the printed path to `sheets.pdf` under `Workspace-EN/issue`. If a DWG was created, check its layout tabs in your CAD application.

Add `--quiet` to any launcher to skip the final keypress. When running `cadbereit.exe` directly, use `--lang en` or `--lang ru` for one command. In PowerShell, set `$env:CADBEREIT_LANG = 'en'` or `$env:CADBEREIT_LANG = 'ru'` for the current session.

**DWG export** requires the .NET 8 x64 Runtime. The adapter is included. The launchers use `--auto-dwg` and skip DWG if the runtime is missing. To require DWG, use `--dwg` and check for `model.dwg`. DXF, PDF and PNG work independently. Install Arial to display the drawing labels in CAD.

## Create a drawing set in PowerShell

After running `Start-EN.cmd`, open PowerShell in the extracted folder.

```powershell
Set-Location Workspace-EN
$env:CADBEREIT_LANG = 'en'
$ap = '..\bin\windows-x64\cadbereit.exe'
& $ap doctor --dwg
& $ap eval examples/room-en.ap --style styles/en-arch.json --out issue/office.aproj
& $ap issue issue/office.aproj --dir issue/office --dwg --brief
& $ap issue examples/album.ap --dir issue/album01 --dwg --brief
```

The office example uses English sheet labels, dimensions in millimetres and elevations in metres. Drawing text belongs to the project. Changing the interface language preserves the content of existing drawings.

Choose a new output directory for each issue. `examples/album.ap` contains a plan and two sections on three sheets. `examples/continuation.ap` continues the sheet numbering. Keep `model.aproj` for edits. Check dimensions, title blocks and engineering choices against your own brief before using a sample as a starting point.

To try a ventilation plan with an axonometric view and a seven-section schedule, run both commands and compare the schedules on sheet two. The second command changes the airflow on one branch.

```powershell
& $ap issue examples/airflow.ap --dir issue/air --dwg --brief
& $ap issue examples/airflow.ap --set Q1=420 --dir issue/air2 --dwg --brief
```

## Inspect a DWG and revise the source model

In the same folder, use PowerShell 7.3 or later to list the layers and the first three dimensions.

```powershell
& $ap inspect issue/album01/model.dwg --dwg --query layers
& $ap inspect issue/album01/model.dwg --dwg --query 'entities(type="DIMENSION",limit=3)'
```

`inspect` reads an external DXF or DWG without modifying it. To change the room name from “Office” to “Studio” in the saved project, create `input/rename.ap` as a UTF-8 file containing the following line. Use the original Russian strings so the search matches the sample.

```text
replace_text("Кабинет","Студия",field="name",type="room",expect=1)
```

Generate a new revision. The patch stops if it finds anything other than one matching room.

```powershell
& $ap issue issue/album01/model.aproj --patch input/rename.ap --dir issue/album02 --dwg --brief
```

## Connect an AI client

Open `Workspace-EN` in the client and check the `cadbereit` server profile. The agent instructions are in `.agents/skills/cadbereit/SKILL.md`. Profiles for English include `CADBEREIT_LANG=en`.

| Client | File under Workspace-EN |
| --- | --- |
| Codex | `.codex/config.toml` |
| Claude Code | `.mcp.json` |
| Claude Desktop | `Profiles/claude_desktop_config.json` |
| Gemini CLI | `.gemini/settings.json` |
| Cursor | `.cursor/mcp.json` |
| VS Code with GitHub Copilot | `Profiles/vscode/mcp.json` |
| OpenCode | `opencode.json` |
| Another local MCP client using stdio | `Profiles/launch.json` |

If manual setup is required, merge only the `cadbereit` server entry, including its environment, into the client configuration. Keep existing server entries. The launchers leave global client settings alone. Profiles use absolute paths, so create a new workspace after moving the installation. Share the original ZIP to avoid passing on local paths or project data.

Try this request in your client.

> Load examples/room-en.ap with styles/en-arch.json and set W to 7200 mm. Check the area of 28.8 m², the plan, both sections and the dimensions. Show the sheet and export the drawing set to issue/room01.

## Edit existing DWGs in AutoCAD

The included COM adapter supports targeted edits through ObjectDBX, reopening the copy for verification, layout selection and view controls. Start full AutoCAD for Windows. In the PowerShell session above, run `& $ap autocad status`, then `& $ap autocad help`. Keep the original DWG and apply changes to a new copy. Use a separate COM session for each drawing in a batch.

To expose this adapter over MCP, add `--autocad` to the server arguments for a trusted client. This grants access to the active AutoCAD drawing even outside the working folder. See the [AutoCAD commands and access limits](../../docs/AUTOCAD-EDIT.md) in Russian.

The `autocad sheets` command can place and verify form 3 frames on prepared paper layouts, fill `AP_STAMP_F3` attributes, continue sheet numbering and print selected sheets to one PDF. This requires full AutoCAD, the `GOST2304A.ttf` font and Python with pywin32. Printing also requires pypdf.

## Enable the optional CAD command catalog

The core MCP tools work without Python. For the 248 commands from AutoCAD MCP Pro 1.7.0, use CPython 3.13 or 3.12 x64. Open a separate PowerShell 7 session in the extracted folder.

```powershell
& .\adapters\cad\setup.ps1 -Remember
$env:CADBEREIT_LANG = 'en'
& .\bin\windows-x64\cadbereit.exe setup --workspace WorkspaceCAD-EN --auto-dwg --quality --cad
```

The installer creates a separate Python environment. It uses PyPI unless you pass `-Wheelhouse` with a trusted local folder containing all required wheels. `-Remember` saves the interpreter path inside the extracted installation. Open `WorkspaceCAD-EN` in your client.

With `--cad`, the client can search, describe and invoke commands. Use `--cad-full` in the MCP launch arguments to list each command separately. The default engine works with DXF through ezdxf. Adding `--cad-com` gives a trusted client control of a running AutoCAD session. Check `system_capabilities` for the current engine before you rely on a command. See the [CAD reference](../../docs/CAD.md) in Russian.

## Support and licensing

All CADBereit features are free. Contributions to development are voluntary. AutoCAD and external AI services have their own terms.

The license for CADBereit's own code has yet to be selected. See the [third-party notices](../../docs/THIRD_PARTY.md) for bundled components. File checksums are listed in `SHA256SUMS`.

Further reading in Russian includes the [project language](../../docs/LANGUAGE.md), [sheets and title blocks](../../docs/SHEETS.md) and [agent workflow](../../docs/AGENT.md).
