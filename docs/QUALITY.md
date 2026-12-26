# Проверка чертежей и пакетная печать

[English](#english)

Запустите `Start.cmd` из распакованного архива. В рабочей папке `Workspace` появятся профили MCP с режимом `--quality`. При обновлении сохраните свои исходники и создайте новую рабочую папку. Для проверки компоновки установка AutoCAD не требуется.

1. Загрузите модель через `draw` с полем `source` или `code`. Вызовите `check`.
2. При конфликте откройте `preview(issue=0)`. Нумерация начинается с нуля. Проверьте исправления через `autofix` и `preview`. Сервер переносит только свободные подписи и полки высотных отметок на рабочей копии. Авторские координаты сохраняются в APROJ.
3. Для запрета выпуска при нерешённом конфликте укажите `strict_layout=true` в `export`. Статус `layout_only` относится к геометрической проверке. Он не подтверждает печать.

### Проверка модели через AutoCAD

Нужны AutoCAD Core Console, Python с ezdxf и Pillow и утилита Poppler `pdftoppm`. Укажите абсолютный путь к python.exe в `CADBEREIT_PYTHON` или в файле `bin/windows-x64/autocad/python.path`. Добавьте pdftoppm в PATH или укажите путь к нему в `adapters/cad/renderer.path`. Для нестандартной установки задайте `ACCORECONSOLE` с путём к accoreconsole.exe. Для английского имени формата бумаги задайте `CADBEREIT_PLOT_LANG=en`. Переменные должны быть доступны процессу MCP.

Из корня архива создайте отдельную папку с профилями для печати и откройте её в клиенте MCP.

```powershell
.\bin\windows-x64\cadbereit.exe setup --workspace WorkspacePlot --quality --auto-dwg --autocad
```

Команда `batch` принимает до 32 доверенных файлов AP или APROJ. Для каждого задания выберите один вид модели. При единственном виде можно не задавать `view`. Имена в примере условные. Для проверки без печати уберите `proof` и `out`.

```json
{
  "proof": true,
  "out": "issue/run01",
  "jobs": [
    {"id": "plan", "source": "input/office.aproj", "view": "floor"},
    {"id": "section", "source": "input/office.aproj", "view": "cut"}
  ]
}
```

Если один файл не прошёл проверку, изучите `results`, исправьте причину и повторите запрос. Статус `reused` означает, что исходная геометрия, окно печати, профиль и контрольные суммы DWG и PDF совпали. Храните отчёты вместе с чертежами в доверенной папке. Для нового AUDIT используйте новую папку. Если изменили готовый файл вручную, выберите другое имя задания. Подробности в [руководстве агента](AGENT.md).

Проверяется отпечаток одного вида в пространстве модели. Перед выдачей отдельно просмотрите компоновки листов, читаемость текста и соответствие заданию.

## English

Extract the ZIP and run `Start-EN.cmd`. Profiles in `Workspace-EN` enable `--quality`. Preserve existing sources and create a fresh workspace for an upgrade. Layout checks work without AutoCAD.

1. Load a source file or script with `draw`, then run `check`.
2. Open `preview(issue=0)` to see the first conflict. Use `autofix` and `preview` to review adjustments on a copy. Only free labels and elevation shelves can move. APROJ retains the original coordinates.
3. Use `export` with `strict_layout=true` to block unresolved conflicts. A `layout_only` result covers geometry only.

### AutoCAD model plots

Install AutoCAD Core Console, Python with ezdxf and Pillow, and Poppler pdftoppm. Set `CADBEREIT_PYTHON` to the absolute python.exe path or save it in `bin/windows-x64/autocad/python.path`. Make pdftoppm available through PATH or put its absolute path in `adapters/cad/renderer.path`. For a custom AutoCAD installation set `ACCORECONSOLE` to the console executable. Set `CADBEREIT_PLOT_LANG=en` for the English A3 paper name. The MCP process needs these settings.

From the extracted folder, run the following command and open the new workspace in your MCP client.

```powershell
.\bin\windows-x64\cadbereit.exe --lang en setup --workspace WorkspacePlotEN --quality --auto-dwg --autocad
```

Use the JSON example above with `batch`. Pass up to 32 trusted AP or APROJ sources, one model view per job. If a model contains one view you can omit `view`. Omit both `proof` and `out` for a layout check without writing files.

If a job fails, inspect `results`, fix the issue and repeat the request. The server verifies the model geometry, plot window, profile and file hashes before reusing a DWG and PDF pair. Keep receipts with their files in a trusted directory. Use a new directory to force a fresh AUDIT. Use another job ID to preserve manually edited output. After 100 seconds the server defers remaining jobs. Allow a 300-second timeout for AutoCAD and repeat the request to continue.

Plot verification covers one model view. Review paper layouts, legibility and design requirements separately.
