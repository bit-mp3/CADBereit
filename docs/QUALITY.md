# Проверка чертежей и пакетная печать

[English](#english)

## Проверка готового DWG в 0.5.0

Для работы без браузера запустите `Start.cmd` и откройте папку `Workspace` в MCP-клиенте. В комплекте Windows с .NET 8 x64 запрос `understand_dwg` с аргументами `{"drawing":"plan.dwg"}` читает файл без запуска AutoCAD. Ограничение на входной DWG составляет 8 МиБ.

* `section="building"` показывает этажи, марки помещений, замкнутые контуры и признаки стен. В `components` подсчитаны элементы геометрии, в `openings` сгруппированы вероятные двери и окна. Площадь из подписи и площадь контура возвращаются раздельно.
* `section="networks"` ищет оборудование, разрывы прямолинейных участков и возможные связи на плоскости XY. Пересечение в плане само по себе не подтверждает соединение. Здесь нет расчёта расхода и проверки правильности аксонометрии.
* `section="sheets"` проверяет размеры листов, предполагаемые рамки и штампы, текст и прямоугольные видовые экраны. `section="all"` объединяет разделы. Просматривайте поля `coverage`, `unsupported` и `truncated` перед выводами.
* `{"drawing":"plan.dwg","query":"Кабинет","layout":"Model"}` ищет текст, слои и блоки. Параметры `layer`, `layout` и `handle` требуют точного совпадения без учёта регистра. Путь вложенной детали вида `A2/1/0` работает только для чтения. Для следующей порции передайте `next` как `offset`.

### Обмер чужих DWG и DXF

В режиме `--quality` команда `trace_dwg` читает оси сетей без меток CADBereit и запуска AutoCAD. Для DWG включите `--dwg` или `--auto-dwg`. Исполняемый файл Windows с адаптером DWG работает без веб-сервера. Для DXF достаточно самого CADBereit. При обычном `--cad` дополнительные команды загружаются при первом обращении. `inspect(topic="environment")` показывает это в `cad_loaded`. Режимы `--cad-full` и `--cad-com` по-прежнему запускают адаптер сразу.

1. Вызовите `understand_dwg` с `{"drawing":"plan.dwg","section":"rooms"}`. Для следующих комнат передайте `offset` из `next` и `source_sha256` первого ответа. Ведомость отмечает источник границ, отключённые служебные слои, площадь в м² и расхождения с подписями. Признаки помещения требуют проверки по подоснове.
2. Запросите `trace_dwg` с `{"drawing":"plan.dwg","section":"layers"}`. Выберите слои с осями труб. Номер схемы, подписи и контуры оборудования могут находиться на одном слое с планом. Для выбора области используйте `window` в единицах чертежа. Включаются только объекты, целиком попавшие в окно.
3. Для сравнения задайте второй файл в `baseline`. Системы координат и имена слоёв могут отличаться. Ниже приведён пример для двух планов.

```json
{
  "drawing": "plan.dwg",
  "layers": ["СО_Подача", "СО_Обратка"],
  "min_pitch_mm": 100,
  "baseline": {"drawing": "prior.dwg", "layers": ["OV-T1", "OV-T2"]}
}
```

`difference` даёт разность величин для выбранных трасс. При неполной выборке проверьте `missing_layers`, `empty_layers`, `unsupported_on_selected_layers`. В отчёт входят видимые печатаемые оси модели верхнего уровня LINE, открытые POLYLINE, LWPOLYLINE и ARC. Длины дуг вычисляются по углу и радиусу. Наклонные отрезки, содержимое блоков и замкнутые обозначения в метраж не входят. При неопределённом INSUNITS передайте подтверждённый `mm_per_unit`. Порог 100 мм в примере условный, проверка шага по умолчанию выключена.

Для детализации укажите `section` со значением `routes`, `crossings`, `ends` или `issues`. Измерения даны в мм, длина трасс в м. Разность отметок по Z помогает проверять пересечения. Точка на плане не доказывает физического контакта. Конец может приходиться на оборудование. При разрыве проверьте арматуру и принадлежность линий одной ветви. Порог `gap_mm` по умолчанию равен 5 мм. Значение 0 отключает поиск разрывов.

`candidate_operation` даётся лишь для части разрывов. Проверьте предложение через `revise` с `operations`, исходной контрольной суммой и `dry_run=true`. Исправление через AutoCAD требует доверенного входного DWG. Запишите отдельную копию и повторите обмер по ней с исходником в `baseline`. Сверьте изменения и печать. Инструмент не изменяет файл сам.

Для ведомости окон, дверей и проходов вызови `understand_dwg` с `section="openings"`. Листай по `next`, закрепи `source_sha256`. `doors` содержит признаки дверных проёмов. `passages` содержит зазоры между подтверждёнными торцами перегородок, ведущие в разные помещения. Для них тип полотна неизвестен. Сверяй `rooms`, `room_marks` и `handles`. У простой распашной двери `leaf_mm` измеряется по дуге. Проверь `conflicting_doors`, `adjacency_check` и `width_check`. Для неизвестной стороны сохраняй неопределённость.

Если есть `blocking_reasons`, разберись с каждым пунктом. `issue_count` считает конфликты на чертеже. Значение `0` не гарантирует исправность базы и полноту проверки. Пустые и недоступные надписи смотри в `unmeasured_by_reason` и `unmeasured_examples`. При `awaiting_visual_check` проверь каждый лист через `proof_dwg`. Перед правкой сохрани исходный хеш.

Для `XDATA` передавай проверенную предыдущую версию этого же DWG в `baseline`, закрепи оба `source_sha256` и используй одинаковые слои, окно и единицы. Если единственный разрыв устраняется с точным совпадением всех доступных записей объектов, `proposal.restores_baseline` будет `true`. Иначе проверь `blocked_reason`. Не удаляй данные приложений ради правки. Пробуй `proposal.operations` через `revise` с `dry_run=true`. Работай с копией. Повтори `trace_dwg`, `review_dwg` и сравнение печати. Совпадение геометрии не гарантирует корректность внешних связей.

### Проверка модели ТГВ

В профиле `--quality` вызовите `verify_tgv` с относительным путём `drawing` и при наличии `source_sha256`. Нужен UTF-8 DXF до 16 МиБ или DWG до 8 МиБ с локальным адаптером `--auto-dwg`. Вариант командной строки из корня проекта работает без запущенного AutoCAD.

```powershell
cadbereit check-tgv house.dwg
cadbereit check-tgv house.dxf --inlet-curve '[[20,3],[40,9],[60,18]]'
```

Данные в примере условные. Для проверки конкретного клапана подставьте его характеристику. До 128 пар [м³/ч на один клапан, Па] в порядке увеличения расхода. Внутри интервала применяется линейная интерполяция. Выше последней точки возможна только нижняя оценка потерь для неубывающей характеристики. Ниже первой точки оценка пропускается. Для параллельных клапанов одной модели ограничение даёт наибольший расход через один клапан. Потери не складываются. В `inlet_allowance` показан худший и лучший остаток давления по этажам до притока. Сценарий с коэффициентом сопротивления хранится отдельно от проверки по каталогу.

Программа заново измеряет объекты модели. В типовых планах с разметкой `cadbereit.tgv/1` проверяются границы помещений, проёмы и поворот створок, привязка номеров и мощности, приборы и подключения, длины с учётом дуг, шаг врезок и уровни труб. Для вытяжки проверяются положение ниш и решёток, сечения, общий участок санузла, сборный стояк и баланс давления. Для квартала проверяются длины осей и число камер и оборудования. Легенда и виды листа не входят в подсчёт. Исходная ведомость задаёт расчётные цели, её происхождение и исходные предположения требуют проверки. Встроенный расчёт не подтверждает соответствие нормам.

| Статус | Как поступить |
| --- | --- |
| `unverified` | Ведомость отсутствует или недоступна. Начните с `understand_dwg`. |
| `failed` | Проверьте коды A (план), H (отопление), V (вентиляция), S (сеть) и листы. |
| `needs_review` | Геометрические проверки пройдены, есть замечания к расчёту. Уточните вводные или измените проект. |
| `checked` | Автоматические проверки пройдены для заданных данных. Проверьте печать и применимость решений вручную. |

Команда возвращает код 0 только при `releasable=true`. В отчёте `proof_dwg` инженерные результаты находятся в `engineering`. Сверяйте контрольную сумму после каждого редактирования. Вызов только читает файл. Python нужен для собственной генерации через `tools/cadbereit_tgv`, для проверки готового чертежа достаточно локальной сборки. Для генерации установите в рабочем окружении ezdxf, Shapely 2, NumPy, Pillow и fontTools.

### Исправление с сохранением положения текста

В профиле `Review-DWG.cmd` сначала вызовите `review_dwg` с `{"drawing":"plan.dwg","trusted":true}`. Укажите `mode="repair"`, `source_sha256` из отчёта и новый путь `out="checked.dwg"`. При пересчёте выравнивания AutoCAD может изменить точку вставки TEXT. CADBereit проверяет прогноз на отдельной копии и компенсирует сдвиг изменением точки выравнивания. Результат публикуется только после повторного открытия и сверки исходных измерений. Поле `restored_baselines` показывает количество компенсаций. Необъяснимое изменение, неполное измерение при компенсации или риск подмены шрифта блокируют такой выпуск. Отдельный режим `repair_database` сохраняет поведение AutoCAD без компенсации.

Если указаны `free_layers`, после проверки базы обрабатываются свободные примечания в модели. Возможен перенос горизонтального TEXT от другой надписи или от одиночного горизонтального LINE со свободными концами. Привязанные и неоднозначные случаи требуют просмотра. Сервер не удаляет объекты по совпадению линий. При отсутствии правок `committed=false`, файл не создаётся.

### Сравнение отпечатков

Вызовите `proof_dwg` с `drawing`, `trusted=true`, хешем соответствующего файла и новой папкой `out="before"`. Повторите для новой копии с её хешем, `out="after"` и `baseline="before"`. Параметр `preview=1` вернёт первый PNG в MCP. Доступны от одного до шести листов A0, A1, A2, A3 или A4 в мм при печати пространства листа 1:1 от начала координат. Для выборки используйте `layouts` с точными именами. Поддерживаются печать через DWG To PDF.pc3 и Poppler. Укажите полный путь к `pdftoppm.exe` в `CADBEREIT_PDFTOPPM` или добавьте его каталог в PATH. Для английского имени формата задайте `CADBEREIT_PLOT_LANG=en`.

Для каждого листа сохраняются PDF и PNG. Файл `proof.json` содержит контрольные суммы, риск пустого листа или обрезки, точное число изменённых пикселей и области отличий. Поле `isolated_ink` отдельно показывает штрихи, рядом с которыми нет прежнего отпечатка в пределах пикселя. Растеризация мелких символов может различаться даже при повторной печати одного файла. Сравните области на PDF перед выдачей.

### Отдельные операции в AutoCAD

Распакуйте сборку в новую папку, запустите `Review-DWG.cmd` и откройте `WorkspaceReview` в MCP-клиенте. В этом профиле включены `--quality --auto-dwg --autocad`. Нужны полный AutoCAD под Windows и .NET 8 x64. Работайте только с доверенными файлами. Обычный Start оставляет AutoCAD отключённым.

1. Поместите копию файла в рабочую папку. Вызовите `review_dwg` с аргументами `{"drawing":"plan.dwg","trusted":true}`. Параметр `project` не нужен. Для следующей страницы передайте `offset` из поля `next`.
2. При ошибках базы используйте `mode="repair_database"`, `source_sha256` из отчёта, `trusted=true`, тот же `drawing` и новый `out="checked.dwg"`. AutoCAD запускает AUDIT на копии. CADBereit повторно открывает её, проверяет базу, слои, объекты, группы и блоки. Подмены шрифтов и изменение габаритов текста требуют проверки на бумаге.
3. Для переноса укажите при сканировании `free_layers=["Примечания"]`. Выбирайте только слои свободных надписей модели. Проверьте `operations`. Чтобы применить их на новой копии, добавьте `mode="fix_labels"`, хеш и новый путь DWG. Сервер повторит поиск. При отсутствии изменений `committed=false`, файл не создаётся.

AutoCAD измеряет доступный плоский TEXT и MTEXT верхнего уровня по отдельным пространствам. Координаты замечаний даны в единицах DWG. Вложенные подписи и наложения через видовые экраны оцениваются приближённо. Внешние ссылки и инженерные решения требуют отдельной проверки. Лимит переноса свободных примечаний составляет 64 за проход. Успешный AUDIT не подтверждает качество печати.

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

### Как проверить шрифты и положение текста

При открытии AutoCAD сообщает о подменах даже для неиспользуемых стилей. Сравните `font_substitution_count` с `font_usage.affected_top_level` и `affected_block_members` внутри `font_usage`. В отчёте отдельно подсчитаны надписи верхнего уровня и элементы определений блоков. Число вставок не умножает этот счётчик. Для встроенного форматирования MTEXT, атрибутов и внешних ссылок отдельно проверьте печать. CADBereit не загружает шрифты из DWG и не меняет системные шрифты.

Для выровненного TEXT начало строки и точка выравнивания могут различаться. AutoCAD при исправлении базы может пересчитать начало строки по прежней привязке. На временной копии сервер запрашивает такой пересчёт в памяти и закрывает документ без сохранения. До записи смотрите `predicted_realignment`, `predicted_by_layout` и `alignment_examples`. Наличие прогноза приостанавливает автоматические переносы свободных подписей. После исправления сравните `predicted_before`, `realigned_text` и `realigned_by_layout`. Непредсказанное смещение или изменение метрик посторонней надписи блокирует выдачу копии. Даже ожидаемый пересчёт бывает заметен на бумаге. Сравните отпечатки исходника и копии при одинаковых настройках.

## English

### Review an existing DWG in 0.5.0

Use `Start.cmd` and `Workspace` for MCP without a browser. In the Windows package, `understand_dwg` with `{"drawing":"plan.dwg"}` reads up to 8 MiB offline. Choose `section` from `building`, `networks`, `sheets`, `all` or `find`. Supply `query` for substring search or `layer`, `layout`, `handle` for exact matches. Use `next` as `offset`. Nested paths are read-only. Check coverage and truncation. Primitive counts, grouped opening candidates, room labels, inferred contours and XY network contacts are separate evidence. Verify engineering decisions independently.

After scanning, use `review_dwg` with `mode="repair"`, the scan hash, trusted input and a fresh output DWG. This mode compensates verified justified TEXT shifts by adjusting alignment points. It reopens and compares all measured baselines before optionally treating model notes on `free_layers`. Check `restored_baselines` and the remaining issues. Unbound horizontal notes may move away from a single isolated horizontal line. Plain `repair_database` retains AutoCAD's recalculation.

Call `proof_dwg` twice, passing each file's `drawing`, `source_sha256` and `trusted=true`. Use a new directory `out="before"` first, then `out="after"` and `baseline="before"`. Optional `layouts` selects 1 to 6 metric A0 to A4 paper layouts at 1:1 from origin. Set `preview=1` for the first image. Set `CADBEREIT_PDFTOPPM` to an absolute Poppler executable path and `CADBEREIT_PLOT_LANG=en` for English media names. Review each PDF, PNG and `proof.json`. Inspect raw pixel differences alongside `isolated_ink` with one pixel of tolerance. Repeated plots can vary.

Check `font_usage` for substitutions affecting top-level text and block definition members. Inline font overrides, attributes and xrefs need separate checks. Before database repair, a discarded AutoCAD session predicts possible TEXT realignments in `predicted_by_layout`. Compare with `realigned_by_layout` on reopening. A recalculated baseline can visibly move text even if its alignment point stays fixed. Unexpected shifts of unrelated text block publication. Compare the actual plots.

Run `Review-DWG.cmd` and open `WorkspaceReview` with a trusted MCP client. Requires full AutoCAD on Windows and .NET 8 x64. Use trusted DWG files up to 8 MiB. Call `review_dwg` with `{"drawing":"plan.dwg","trusted":true}`. For another page pass `next` as `offset`. Use `mode="repair_database"` with the scan's `source_sha256` and a fresh DWG `out` for AutoCAD AUDIT on a copy. Scan again. Add `free_layers=["Notes"]` to preview moves of unbound model notes. Use the same layers with `mode="fix_labels"`, hash and new output to recompute and apply up to 64 horizontal TEXT moves. No change creates no file.

This checks planar top-level TEXT and MTEXT separately per space, in drawing units. Names provide hints about layers and blocks. Nested annotations, xrefs and paper-to-model overlays need manual review. Check MTEXT envelopes, coincident lines, line crossings, substituted fonts and changed text extents on a plot. Database integrity does not certify design or print quality.

Extract the ZIP and run `Start-EN.cmd`. Profiles in `Workspace-EN` enable `--quality`. Preserve existing sources and create a fresh workspace for an upgrade. Layout checks work without AutoCAD.

1. Load a source file or script with `draw`, then run `check`.
2. Open `preview(issue=0)` to see the first conflict. Use `autofix` and `preview` to review adjustments on a copy. Only free labels and elevation shelves can move. APROJ retains the original coordinates.
3. Use `export` with `strict_layout=true` to block unresolved conflicts. A `layout_only` result covers geometry only.

### Survey external files

Use `understand_dwg` with `section="openings"` for the paged opening schedule. Follow `next` with the same `source_sha256`. `doors` lists evidence of doors, `passages` lists supported partition gaps between different rooms without assuming a door leaf. Check `rooms`, `room_marks` and `handles`. For simple swings, `leaf_mm` comes from the arc. Review `conflicting_doors`, `adjacency_check` and `width_check`. Keep unknown sides unresolved.

Resolve each `blocking_reasons` entry. A zero `issue_count` covers drawing conflicts only. Check `unmeasured_by_reason`, `unmeasured_examples` and the audit. `awaiting_visual_check` still needs inspection of all plots with `proof_dwg`.

For XDATA, supply a known earlier revision of the same drawing as `baseline`, pin both `source_sha256` values and match layers, window and units. `proposal.restores_baseline` requires a single gap and exact agreement of all exposed entity records after a trial change. Otherwise read `blocked_reason`. Keep application data intact. Test `proposal.operations` with `revise` and `dry_run=true`, write a new copy, then repeat `trace_dwg`, `review_dwg` and plot comparison. Geometry alone cannot validate external links.

Use `understand_dwg` with `section="rooms"` to page through area evidence. Pass `next` as `offset`, with the same source hash. Review the outline source, hidden reference layers and conflicting area labels. For untagged DWG or DXF, start with `trace_dwg` and `section="layers"`. Select exact centerline layers. Pass a `baseline` object with its own drawing, hash, layers and optional window to compare totals. Coordinates for windows and edit proposals are in file units. Measured points use mm and lengths use m. Use `mm_per_unit` only with a known scale. The optional `min_pitch_mm` tests nearby branch points, while `gap_mm` defaults to 5 mm. A plan crossing is not proof of a connection. Check explicit Z levels, fittings and pipe clearances.

Only whole, visible, plottable top-level model LINE, ARC and open 2D polylines are measured. Inspect coverage, unsupported geometry, empty layers and unexpanded inserts. Page through `issues`, `ends`, `routes` or `crossings`. Check candidate operations with a separate `revise` dry run, write a new drawing and measure the result. The compact `--cad` profile loads its additional engine on demand. Check `cad_loaded` with `inspect(topic="environment")`. Full and COM profiles still initialize immediately.

### Engineering checks

The `--quality` profile includes `verify_tgv` for annotated heating, exhaust and district layouts. Use a relative `drawing` path and optionally the current `source_sha256`. Run `cadbereit check-tgv house.dwg` from the workspace. UTF-8 DXF is limited to 16 MiB. DWG requires the local adapter and is limited to 8 MiB. The read-only verifier measures actual geometry against embedded `cadbereit.tgv/1` data. It checks room boundaries and door swings, terminal and label placement, pipe lengths, bend radii, tee spacing and elevations, duct connections, the shared sanitary feed and riser, site axes, inventories and viewport scales. The independent Python generator tools are optional.

For identical inlets, pass a catalogue `inlet_curve` of 2 to 128 pairs [m³/h per valve, Pa], increasing in flow and nondecreasing in pressure drop. The native CLI accepts the JSON array after `--inlet-curve`. Linear interpolation applies only inside the range. Above the range only a lower bound is available. The program does not sum losses across parallel inlets. The trial coefficient scenario is retained for comparison.

Missing data returns `unverified`. A detected drawing mismatch returns `failed`. Calculation warnings produce `needs_review`. Only `checked` returns a zero exit code for a completed check. Inspect `proof_dwg.engineering` alongside native audit and plot results. A passed check applies only to the supplied schedule. Independent engineering review is required.

### AutoCAD model plots

Install AutoCAD Core Console, Python with ezdxf and Pillow, and Poppler pdftoppm. Set `CADBEREIT_PYTHON` to the absolute python.exe path or save it in `bin/windows-x64/autocad/python.path`. Make pdftoppm available through PATH or put its absolute path in `adapters/cad/renderer.path`. For a custom AutoCAD installation set `ACCORECONSOLE` to the console executable. Set `CADBEREIT_PLOT_LANG=en` for the English A3 paper name. The MCP process needs these settings.

From the extracted folder, run the following command and open the new workspace in your MCP client.

```powershell
.\bin\windows-x64\cadbereit.exe --lang en setup --workspace WorkspacePlotEN --quality --auto-dwg --autocad
```

Use the JSON example above with `batch`. Pass up to 32 trusted AP or APROJ sources, one model view per job. If a model contains one view you can omit `view`. Omit both `proof` and `out` for a layout check without writing files.

If a job fails, inspect `results`, fix the issue and repeat the request. The server verifies the model geometry, plot window, profile and file hashes before reusing a DWG and PDF pair. Keep receipts with their files in a trusted directory. Use a new directory to force a fresh AUDIT. Use another job ID to preserve manually edited output. After 100 seconds the server defers remaining jobs. Allow a 300-second timeout for AutoCAD and repeat the request to continue.

Plot verification covers one model view. Review paper layouts, legibility and design requirements separately.
