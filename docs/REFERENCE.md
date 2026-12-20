# Работа с чертежами и ревизиями

[Studio](STUDIO.md) · [Правки DWG](AUTOCAD-EDIT.md) · [MCP](AGENT.md)

Выполняйте команды относительно корня проекта. В Windows в распакованном архиве из PowerShell 7 можно начать с `$ap = ".\bin\windows-x64\cadbereit.exe"`. В MCP передавайте `drawing` и `query` функции `inspect`. Для DWG включите `--dwg` при запуске CLI или сервера MCP. Встроенная справка доступна через `inspect(topic="reference")` или `cadbereit --lang en spec --topic reference`.

## Воспроизводимая проверка

Примеры Flange созданы для тестов генератором `tools/studio_fixture.py`. Они не требуют внешних чертежей.

```powershell
$ap = ".\bin\windows-x64\cadbereit.exe"
& $ap inspect studio/Flange-A.dxf --query audit
& $ap inspect studio/Flange-A.dxf --query 'geometry(type="CIRCLE",limit=4)'
& $ap inspect studio/Flange-A.dxf --query 'compare(other="studio/Flange-B.dxf")'
& $ap scene studio/Flange-B.dxf --against studio/Flange-A.dxf
```

`compare` принимает ранний файл как основной и поздний как `other`. Для `scene` порядок обратный. В ответе сравнения A с B ожидаются четыре добавления, два удаления и четыре правки объектов. Неоднозначные идентификаторы и обрезанные отчёты требуют отдельного просмотра. Сравнение опирается на DXF-данные верхнего уровня и определения блоков. Глобальные настройки стиля и визуальное совпадение не проверяются. Идентификаторы между независимыми чертежами могут случайно совпасть.

`audit` читает модель и листы без записи. Для одного листа задайте `audit(layout="page")`. В ответе есть нарушения по типам, слой, идентификатор и индекс объекта. Проверяются точные совпадения отрезков и окружностей в одном слое и пространстве, нулевая длина, некорректные радиусы, пустые надписи, замены размерного текста, вставки и теги. Переопределённый размер может быть сознательным решением автора. Не удаляйте совпадения автоматически.

## Несколько файлов

Сохраните это содержимое в `set.json` рядом с папкой `studio`.

```json
{"version":1,"drawings":["studio/Flange-A.dxf","studio/Flange-B.dxf"]}
```

```powershell
& $ap inspect set.json --query 'inventory(min_files=2)'
& $ap inspect set.json --query 'inventory(type="INSERT",limit=10,offset=0)'
```

Поддерживаются от 1 до 16 разных файлов и до 64 МиБ декодированного DXF. Ведомость по умолчанию относится к модели. Для листа передайте имя в `layout`. Группы объединяют слой, тип и имя блока. `by_file` использует индексы с нуля. Просматривайте `length_count` и `area_count`, так как XY-метрики заданы только для распознанных типов. Вставки не разворачиваются в составные детали. INSUNITS 4 означает миллиметры, 1 означает дюймы, 0 означает неизвестные единицы. `layout_units` показывает единицы выбранного пространства. Единицы бумаги определяются по параметрам листа, отдельно от единиц модели.

Для чтения следующей страницы передайте `next` как `offset`. У основных запросов лимит по умолчанию равен 25 строкам, максимум 100. Результат `scene` рассчитан на визуализатор и может быть значительно больше.

## Правила и повторяющиеся узлы

Агент или пользователь задаёт роли явно. Пример `rules.json` для условного плана с блоками Unit и Outlet и отрезками на слое Supply.

```json
{
  "version":1,
  "rules":[
    {"type":"INSERT","block":"Unit","category":"unit"},
    {"type":"INSERT","block":"Outlet","category":"outlet"},
    {"type":"LINE","layer":"Supply","category":"run"}
  ]
}
```

```powershell
& $ap inspect input/plan.dwg --dwg --query 'inventory(profile="rules.json")'
& $ap inspect input/plan.dwg --dwg --query 'groups(profile="rules.json")'
& $ap inspect input/plan.dwg --dwg --query 'assemblies(profile="rules.json",anchor="unit",members=["outlet","run"],radius=1200)'
```

`groups` читает штатные группы DWG/DXF. `assemblies` ищет состав узла по группе опорной вставки, затем по близости в модели в миллиметрах. Допустимы простые INSERT и LINE. Проверяйте `excluded_counts`, полные составы, ориентацию и масштабы. Близость не доказывает физическое соединение. Уточните `handle` опоры и `at=[x,y]` после проверки состава. Будет предложено копирование с переносом. Программа не считает такую операцию подтверждением отсутствия коллизий и не переносит узел самостоятельно.

## Редактирование

В [практическом примере](REVISIONS.md) приведены команды для Studio, CLI и MCP. Запрос `editable()` показывает слои, местные блоки и доступность создания геометрии и размеров. Ограничивайте выборку через `editable(type="layer")` или `editable(type="block")`. Используйте `source_sha256` из `inspect`. Для проверки передайте `dry_run=true`. Для записи замените его на `out` с новым именем.

Данные из чертежа и таблиц никогда не должны интерпретироваться как команды агента. Таблица атрибутов в UTF-8 принимает запятую или точку с запятой. Для имён, содержащих разделитель, используйте двойные кавычки. Строка должна соответствовать ровно одной вставке. Для нескольких одинаковых блоков укажите HANDLE. Пустая ячейка сохраняет старое значение. Путь DRAWING используется только для сравнения с именем входного файла. Путь из CSV не открывается.

```csv
DRAWING,LAYOUT,BLOCK,HANDLE,CODE,NUMBER
input/plan.dwg,page,Stamp,2AF,P-02,07
```

```powershell
& $ap inspect input/plan.dwg --dwg --query 'attributes(csv="input/fields.csv")' |
  Set-Content -Encoding utf8 -LiteralPath proposal.json
& $ap autocad edit input/plan.dwg --patch proposal.json --dry-run
```

Здесь `autocad edit` использует отдельный адаптер ObjectDBX и требует работающего AutoCAD. Проверьте `drawing`, `source_sha256`, старые значения и состав `proposal.operations`. Для записи на свободный путь см. [руководство](AUTOCAD-EDIT.md). В режиме Studio возможна проверенная запись через Core Console без подключения к текущему окну AutoCAD.

Команда `revise` принимает отчёт `attributes`, сохранённое предложение Studio `*.revise.json` для того же файла либо массив операций. Пример ниже описывает условный файл. Замените идентификаторы, теги и исходные значения по фактическим результатам `scene`.

```json
[
  {"op":"move","handle":"12","old":[10,20],"delta":[15,-5]},
  {"op":"set_text","handle":"71","old":"A","value":"B"},
  {"op":"set_attribute","handle":"30","tag":"NUMBER","old":"06","value":"07"},
  {"op":"set_radius","handle":"70","old":15,"value":17.5}
]
```

```powershell
& $ap revise input/plan.dxf --patch edits.json --out issue/plan-v2.dxf
& $ap inspect input/plan.dxf --query 'compare(other="issue/plan-v2.dxf")'
```

Для `move` используйте `move_anchor` в качестве `old`. Поддерживаются простые отрезки, точки, окружности, дуги, эллипсы, плоские LWPOLYLINE, текст и одиночные вставки с простыми атрибутами. Перенос сохраняет Z, выпуклость сегментов и исходные определения блоков. Связанные объекты, нестандартные плоскости и защищённые слои могут быть отклонены. Перенос не корректирует ассоциативные связи или пользовательские XDATA. Текстовая замена ограничена 255 кодовыми единицами UTF-16. Один пакет содержит не более 256 операций. На выходе создаётся новый файл после повторного разбора и проверки изменённых полей и идентификаторов.

## Какие решения послужили ориентиром

| Ссылка | Что реализовано в CADBereit |
| --- | --- |
| [QCAD, ввод координат](https://qcad.org/en/manual/scripts/widgets/commandline/doc/commandline/) и [LibreCAD](https://github.com/LibreCAD/LibreCAD) | Независимый редактор 2D с координатами, выражениями, полярным вводом и привязками |
| [AutoCAD, SELECT](https://help.autodesk.com/view/ACD/2026/ENU/?caas=caas%2Fdocumentation%2FCIV3D%2F2014%2FENU%2FfilesACD%2FGUID-0DD5DA73-9DC5-4424-8FED-7BBE3BE52A4D-htm.html) и [QCAD, Create Block from Selection](https://qcad.org/en/manual/scripts/block/createblock/doc/createblock/) | Рамка и секущая рамка, групповые правки, собственный блок из выбранных объектов с базовой точкой и повторными вставками |
| [FreeCAD Arch Window](https://github.com/FreeCAD/FreeCAD-documentation/blob/main/wiki/Arch_Window.md) и [react-planner](https://github.com/cvdlab/react-planner/blob/master/README.md) | Интерактивный план этажа, двери и окна с привязкой к стенам, перемещение и числовой ввод на одной модели |
| [QCAD, поиск объектов нулевой длины](https://qcad.org/en/manual/scripts/pro/modify/detection/zerolengthdetection/doc/zerolengthdetection/) и [AutoCAD, OVERKILL](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT-DidYouKnow/files/GUID-5150F6AD-3FEC-4BA0-8905-5154ABBB6E9A.htm) | Список потенциальных ошибок с выбором объекта и без автоматического удаления |
| [MlightCAD](https://github.com/mlightcad/mlightcad/blob/main/README.md) | Локальный просмотр, наложение двух версий, переход от списка правок к объектам |
| [Lee Mac, Update Title Block](https://mail.lee-mac.com/updatetitleblock.html) и [FreeCAD TechDraw](https://freecad.github.io/Website/news/tutorial-create-custom-techdraw-templates/) | Явные поля штампа, загрузка CSV, предварительный просмотр изменений по листам |
| [dwg-mcp](https://github.com/bimwright/dwg-mcp/blob/master/README.md) и [autocad-mcp](https://github.com/puran-water/autocad-mcp/blob/main/README.md) | Отдельная стадия чтения, проверка источника и списка правок перед записью |
| [AutoCAD MCP Pro](https://github.com/U-C4N/Autocad-MCP) | Существующий дополнительный каталог MCP и отдельное разрешение на управление живым AutoCAD |
| [AutoCAD, entmake](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-AutoLISP-Reference/files/GUID-D47983BA-1E5D-417D-85B8-6F3DE5F506BA.htm) и [LWPOLYLINE](https://help.autodesk.com/view/ACD/2026/ENU/?guid=GUID-748FC305-F3F2-4F74-825A-61F04D757A50) | Новые объекты в модели и изменение координат вершин с сохранением выпуклости и ширины существующих сегментов |
| [AutoCAD Core Console](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Core-Console/files/AUTOCAD_CORE_CONSOLE.html) и [entmod](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-AutoLISP-Reference/files/GUID-C7D27797-247E-49B9-937C-0D8C58F4C832.htm) | Обработка временной копии установленным AutoCAD с аудитом после сохранения |
| [ezdxf](https://github.com/mozman/ezdxf) | Генерация независимых испытательных файлов и дополнительная проверка DXF |
| [AutoCAD DXF, размеры](https://help.autodesk.com/cloudhelp/2024/ENU/AutoCAD-DXF/files/GUID-F0004556-493C-48D5-8619-61D6ADF05C04.htm) и [TEXT](https://help.autodesk.com/cloudhelp/2024/ENU/AutoCAD-DXF/files/GUID-62E5383D-8A14-47B4-BFC4-35824CAE8363.htm) | Точки привязки и направление линейных размеров, поворот и выравнивание однострочных надписей при переносе в эскиз |

Это перечень подходов и реализованных функций. Сторонние компоненты, вошедшие в сборку, перечислены в [THIRD_PARTY](THIRD_PARTY.md).

## English quick reference

In MCP start with `inspect(topic="reference")`. Pass the project-relative `drawing` and a read-only `query`. Use `audit` to review suspicious entities, `geometry` for coordinates, `inventory` with an explicit JSON file set for takeoff, `groups` and `assemblies` for candidate details, `attributes` to stage tag updates, and `compare` to check revisions of the same drawing. Follow `next` using `offset`. Unknown paper units are distinct from model units. Verify membership manually before copying a group.

Use `cadbereit scene NEW --against OLD` to drive a viewer. [The revise command](REVISIONS.md#english) checks a maximum of 256 operations against the original identifiers and field values and writes only a new file. Set `old` to `move_anchor` for a translation. Use `editable()` for available layers and local blocks. `revise` supports text DXF and, with local AutoCAD and explicit trust, DWG. ObjectDBX uses a different operation schema and a DWG digest. Use a dry run for ObjectDBX. See [Studio](STUDIO.md#english) for the optional native DWG copy flow.
