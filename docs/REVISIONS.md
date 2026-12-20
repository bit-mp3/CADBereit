# Правка существующего чертежа

[English](#english) · [Интерфейс Studio](STUDIO.md#изменить-внешний-файл) · [Поиск в чертеже](REFERENCE.md) · [ObjectDBX](AUTOCAD-EDIT.md)

В CADBereit 0.3.0 агент и Studio используют один формат операций `revise`. Для начала возьмите [Flange-A.dxf](../studio/Flange-A.dxf) и [revision.json](../examples/revision.json) из поставки. Справа от фланца добавится пластина 160 × 120 мм. Четыре отверстия используют уже имеющийся блок `COUNTERBORE`. Расстояния между центрами составляют 120 и 80 мм.

## Повторить пример

Откройте PowerShell 7 в распакованном каталоге Windows. Для сборки из исходников замените путь к программе на `./target/release/cadbereit.exe`. Задайте свободное имя результата.

```powershell
$ap = './bin/windows-x64/cadbereit.exe'
$src = 'studio/Flange-A.dxf'
$meta = & $ap inspect $src --query 'editable()' | ConvertFrom-Json
$meta.items
$meta.additions
$check = & $ap revise $src --patch examples/revision.json --source-sha256 $meta.source_sha256 --dry-run | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or $check.committed -or $check.verified.created.Count -ne 12) { throw 'Preview failed' }
& $ap revise $src --patch examples/revision.json --source-sha256 $meta.source_sha256 --out plate.dxf
if ($LASTEXITCODE -ne 0) { throw 'Revision failed' }
& $ap inspect plate.dxf --query audit
& $ap inspect $src --query 'compare(other="plate.dxf")'
```

Ожидаются 12 новых объектов в модели и 4 новых определения `*D…` для отображения размеров. Вставки ссылаются на прежнее определение блока. Откройте исходник в Studio, нажмите «Сравнить» и выберите `plate.dxf`. Убедитесь, что исходный фланец остался на месте.

## Как подготовить правку

1. Через `inspect` проверьте `audit`, единицы `insunits` и пространство. Запрос `editable()` возвращает доступные слои, местные блоки и возможности добавления. Для второй страницы передайте `offset` из `next`. Фильтры `editable(type="block")` и `editable(type="layer")` работают отдельно.
2. Запросите `geometry(type="LINE",limit=10)` или другой нужный тип. Для существующих объектов берите из ответа `handle` и исходные числовые значения с полной точностью. Соблюдайте регистр имён слоёв и блоков. Координаты XY задаются в единицах чертежа, углы в градусах против часовой стрелки.
3. Проверьте набор операций с `dry_run=true`. Дождитесь `committed=false` и изучите `verified`. Для записи отправьте тот же набор и тот же `source_sha256` с новым путём `out` вместо `dry_run`. Нельзя заменить исходник или существующий результат.
4. Повторно откройте результат. Сверьте `result_sha256` с `source_sha256` при чтении этой копии. Проверьте координаты, размеры, листы и вывод на печать. При `SOURCE_CHANGED` начните заново с чтения источника. Не переносите старую правку на новую версию автоматически.

### Существующие объекты

| Операция | Данные помимо `handle` |
| --- | --- |
| `set_line` | `old` и `value` содержат по две точки `[[x1,y1],[x2,y2]]` |
| `set_polyline` | `old` и `value` содержат одинаковое число вершин XY. Передайте исходный `closed`. Сохраняются высота, ширины и выпуклость участков |
| `move` | `old` совпадает с `move_anchor`, `delta` содержит `[dx,dy]` |
| `set_layer` | `old` и `value` содержат старое и новое имена слоя |
| `set_radius` | `old` и `value` содержат радиусы для CIRCLE или ARC |
| `set_text`, `set_text_height` | Исходное и новое значение `old` и `value` для простого TEXT |
| `set_attribute` | `tag`, прежняя строка `old` и новая `value` для изменяемого атрибута |

Для одного объекта задайте одну итоговую правку координат. Перенос связанных элементов, редактирование вложенной геометрии, ассоциативные зависимости, MTEXT и произвольные пользовательские объекты имеют ограничения. После перемещения проверьте соседние линии, подписи и размеры.

### Новые объекты

Укажите существующий доступный `layer`. Новые объекты получают собственные идентификаторы. Поля `handle` и `old` опустите. Все добавления относятся к пространству модели.

| `op` | Поля |
| --- | --- |
| `line` | `start` и `end` |
| `polyline` | `points` содержит от 2 до 1024 точек и `closed`. Для замкнутой линии задайте минимум 3 вершины без повтора первой в конце |
| `circle` | `center` и положительный `radius` |
| `arc` | `center`, `radius`, `start_degrees` и `end_degrees` от 0 включительно до 360 исключительно |
| `text` | `at`, `height`, `value`, при необходимости `degrees` |
| `insert` | `at` и `block`, при необходимости единый множитель `factor` и угол `degrees` |
| `dimension` | `start` и `end` задают точки измерения. `axis` принимает `x` или `y`. Точка `at` задаёт положение размерной линии. Дополнительное поле `height` определяет высоту текста в модели |

Для добавления нужен полный текстовый DXF 2007 или новее с записью пространства модели и `$HANDSEED`. Для размера нужен поддерживаемый десятичный стиль без изменения масштаба значения, допусков или дополнительных единиц. В DXF `dimension_style` указывает реальный стиль. При отсутствии указанного в заголовке стиля допустим единственный определённый `Standard`. Если `custom_dimension_height` разрешён, можно переопределить высоту текста для отдельного размера. Укажите высоту в единицах модели. При масштабе стиля 2 и `height=6.5` поправка DIMTXT равна 3,25. В DWG окончательный вид формирует AutoCAD. Значение вычисляется по точкам. Связь с исходным объектом при последующих перемещениях автоматически не создаётся.

Статические вставки используют определения из того же файла. Блоки с атрибутами, признаки динамических данных, внешние ссылки, циклы и неразрешимые вложения исключаются. При создании массива Studio формирует независимые объекты со свойствами слоя. Пользовательские данные, группы и индивидуальные переопределения при таком повторении не копируются.

## DWG через AutoCAD

В Windows укажите `--dwg --autocad` для локального сервера MCP. В `revise` передайте `trusted=true` только для доверенного DWG, который разрешено открыть в установленном AutoCAD. Временная копия открывается даже при пробной проверке. Для CLI используйте тот же набор операций, подготовленный по конкретному файлу.

```powershell
$src = 'input/plan.dwg'
$meta = & $ap inspect $src --dwg --query 'editable()' | ConvertFrom-Json
& $ap revise $src --patch changes.json --autocad --trusted --source-sha256 $meta.source_sha256 --dry-run
if ($LASTEXITCODE -ne 0) { throw 'DWG preview failed' }
& $ap revise $src --patch changes.json --autocad --trusted --source-sha256 $meta.source_sha256 --out plan-v2.dwg
```

Команда запускает AutoCAD Core Console на копии, повторно открывает DWG, выполняет AUDIT и сверяет распознанные объекты, геометрию, группы, листы и определения блоков. Для новых размеров также проверяется видимая числовая подпись. Два запуска AutoCAD могут выдать разные байты из-за служебных данных. Проверяйте хеш именно записанной копии. Проверка не гарантирует сохранность всех непрочитанных данных сторонних расширений.

Studio сохраняет предложение `*.revise.json` с именем файла, хешем и `proposal.operations`. Для передачи через CLI запустите команду из каталога, где исходник лежит под указанным в отчёте именем. Пакет `*.edits.json` для ObjectDBX имеет отдельную схему. Для `revise` используйте полный формат `*.revise.json`.

## MCP и HTTP

Для `revise` не нужен `project`. Из результата `inspect` скопируйте значение `source_sha256`. Пример аргументов ниже содержит заполнитель. Используйте `out` вместо `dry_run` только после проверки результата.

```json
{
  "drawing": "studio/Flange-A.dxf",
  "source_sha256": "<SHA-256 from inspect>",
  "dry_run": true,
  "operations": [
    {"op":"insert","block":"COUNTERBORE","layer":"Contour","at":[530,90]},
    {"op":"dimension","layer":"Dims","axis":"x","start":[510,70],"end":[670,70],"at":[590,46]}
  ]
}
```

В HTTP передайте этот объект в `calls[0].arguments` и `"revise"` в `calls[0].name` на `POST /v1/run`. Доступ через HTTP предназначен для правок DXF. Запись существующего DWG требует отдельного локального режима с AutoCAD. Для `drawing` и `out` используйте относительные пути рабочей папки. Поддерживаются файлы DXF до 16 МиБ, DWG до 8 МиБ, пакет до 256 операций и 8192 новых вершин или примитивов. Файл правки ограничен 1 МиБ.

## English

Start in the extracted Windows package. Run the first PowerShell example with a fresh output name. It reads `studio/Flange-A.dxf`, verifies the source digest and adds a 160 × 120 mm mounting plate with four references to the original `COUNTERBORE` definition. Expect 12 new model entities and four anonymous dimension blocks. Compare the original with `plate.dxf` in Studio.

For an existing file, use `inspect` with `audit`, `editable()` and `geometry()`. Keep the exact source digest, handles, anchors and old field values. Pass `drawing`, `source_sha256`, `operations` and `dry_run=true` to `revise`. For a verified copy, replace `dry_run` with a fresh `out` path of the same type. This tool is independent of model sessions. Existing files are protected. Inspect the new file and check its digest against `result_sha256`. Start again if the source changed.

New entities require an existing writable layer. Omit `handle` and `old`. Use the field names in [revision.json](../examples/revision.json) and the operation tables above. Coordinates use drawing units. Angles are in degrees counterclockwise. Linear dimensions use two extension origins and a point on the dimension line. They are editable and non-associative. A supported decimal style is required. Optional `height` sets model-space text height on the new dimension only. Arrays place independent ByLayer objects. Custom metadata and attribute-bearing or external blocks are outside this workflow.

The HTTP bridge supports text DXF revisions. For DWG use the Windows bundle, local AutoCAD Core Console and MCP over stdio with `--dwg --autocad`. Set `trusted=true` only for a trusted drawing approved for AutoCAD. A dry run opens a temporary copy. Check AUDIT, recognised fields, sheets and the printed drawing before release. Unsupported objects or third-party metadata may require separate verification in CAD. Limits are 16 MiB for DXF, 8 MiB for DWG, 1 MiB per patch file, 256 operations, and 8192 added vertices or primitives.
