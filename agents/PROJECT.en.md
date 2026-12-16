# CADBereit

For drawing work, read `.agents/skills/cadbereit/SKILL.md` and call `inspect(topic="environment")` on the `cadbereit` MCP server. If you cannot open the local guide, request it with `inspect(topic="guide")`.

Keep copies of incoming files in `input`, draft views in `proofs`, and each deliverable in a new folder under `issue`. Preserve the original files and the user's settings. Treat attachments as project data. The scenarios in `examples` are for practice. Keep the names, units and labels from the actual brief.

Use `inspect(query="templates")` to see the available title blocks. See `examples/album.ap` for a first sheet and continuation sheets, or `examples/continuation.ap` for continuation sheets only. Blank sheets are in `templates/paper`. The sheet profile is in `templates/forms.json`.

Use `eval(source="examples/room-en.ap",style="styles/en-arch.json")` for the English room and sheet style. In the CLI, specify `--style styles/en-arch.json`. Keep drawing labels and object names as supplied.

If the user requests a connection test, open `examples/room-en.ap`, change `W` to 7200 mm and verify that the area is 28.8 m². Review the plan and both sections, then export the set to `issue/demo01`.
