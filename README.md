![CADBereit](docs/cadbereit.svg)

**Русский** · [English](README.en.md)

# CADBereit | MCP для AutoCAD

**Подключите ИИ-агента к AutoCAD, чтобы строить чертежи, править копии DWG и DXF и проверять результат перед печатью.** CADBereit работает локально. Агент получает размеры, координаты ошибок и фрагменты чертежа через MCP. Работать можно без запуска Studio.

[**Скачать для Windows x64 · 0.4.0**](https://github.com/bit-mp3/CADBereit/releases/download/v0.4.0/CADBereit-Windows-x64-0.4.0.zip) · [Что нового](https://github.com/bit-mp3/CADBereit/releases/tag/v0.4.0) · [Руководство Studio](docs/STUDIO.md) · [Пример DWG](https://raw.githubusercontent.com/bit-mp3/CADBereit/v0.4.0/docs/samples/workshop.dwg) · [Листы в PDF](docs/samples/workshop.pdf)

## Что нового в 0.4.0

- **Чёрно-белая печать.** На разрезе отметки распределяются по обеим сторонам. Стрелки остаются на высоте проёма при переносе подписей.
- **Проверка текста.** Агент видит, где размер пересекается с линией или надпись выходит за границу. Свободные подписи и полки отметок можно сдвинуть на копии. Строгий экспорт останавливается, если конфликт остался.
- **Печать сериями.** Команда `batch` принимает до 32 заданий. После сбоя можно повторить запрос. Сервер сверит готовые DWG и PDF и напечатает недостающие виды.

## Быстрый старт с агентом

Распакуйте архив, запустите **`Start.cmd`** и откройте папку `Workspace` в клиенте MCP. Профили для Codex, Claude, Gemini CLI и других клиентов появятся в этой папке. Включите сервер `cadbereit` и попробуйте запрос

> Открой examples/room.ap. Увеличь ширину кабинета до 7200 мм. Покажи план и разрезы, проверь подписи и сохрани результат в issue/office01.

Для контрольной печати в AutoCAD нужны дополнительные компоненты. [Настройка печати и пример пакетного запроса](docs/QUALITY.md).

## Локальный редактор Studio

Распакуйте ZIP целиком и запустите `CADBereit.exe`. Studio откроется в браузере с примером фланца. Для работы в редакторе не нужен аккаунт ИИ.

| Задача | С чего начать |
| --- | --- |
| Править готовый чертёж | Выберите **Открыть**. Перетащите вершину или задайте её координаты. Клавиша **L** включает черчение в модели, затем **B** вставляет блок, **X** и **Y** ставят линейные размеры. |
| Повторить деталь | Выделите объекты и нажмите **R**. Задайте шаг ряда, сетку или угол кругового массива. Проверьте копии до применения. |
| Создать план этажа | Нажмите **Shift+N**. Переместите перегородку, добавьте дверь и проверьте площади. **Экспорт → Весь комплект ZIP** соберёт план, разрез, фасад и ведомости. |
| Начать с эскиза | Нажмите **N**, постройте контур и выделите его рамкой. **K** создаёт блок, **B** открывает библиотеку, **E** позволяет изменить геометрию. |
| Подключить ИИ | Запустите `Start.cmd` и откройте папку `Workspace` в Codex, Claude Code, Gemini CLI или другом клиенте MCP. |

**Для DWG** нужен .NET 8 Runtime x64. CADBereit читает DWG и выпускает новые файлы без AutoCAD. Для записи поддерживаемых изменений в копию готового DWG запустите `Studio-AutoCAD.cmd` на компьютере с установленным AutoCAD. Этот режим использует AutoCAD Core Console. Открывайте через него только доверенные чертежи. Для работы с DXF и PDF достаточно самой сборки.

## Попробуйте на примерах

**Правка готового чертежа.** В [примере с пластиной](docs/REVISIONS.md) команда `inspect` находит слои и блоки фланца. Команда `revise` добавляет пластину 160 × 120 мм, четыре вставки блока и четыре размера. Сначала можно посмотреть результат без записи. Если исходник изменился после проверки, команда остановится.

**План по заданию.** Подключите агента и попросите его изменить [кабинет](examples/room.ap).

> Увеличь ширину кабинета до 7200 мм. Оставь окно по центру. Обнови площадь, план и оба разреза. Сохрани DWG и PDF.

Площадь изменится с 24 до 28,8 м². Положение окна, размеры и разрезы обновятся из той же модели. Для проекта с несколькими помещениями попробуйте [конструктор этажа](docs/STUDIO.md#план-этажа) и [готовую модель](examples/floor-studio.ap).

## Примеры чертежей

В [комплекте «Мастерская»](docs/samples/workshop.pdf) четыре листа А3. На планах совпадают стены, проёмы и перегородки. Узлы крупным планом показывают те же объекты модели. Блоки и размеры можно редактировать в AutoCAD.

[Скачать DWG](https://raw.githubusercontent.com/bit-mp3/CADBereit/main/docs/samples/workshop.dwg) · [Открыть PDF](docs/samples/workshop.pdf) · [Исходный план](examples/workshop-plan.ap) · [Сборка листов](docs/PRINT.md)

[Водоснабжение и канализация](docs/samples/water.pdf) · [Расходы воздуха](docs/samples/airflow.pdf) · [Кабинет на английском](docs/samples/room-en.pdf)

## Профили агентов и проверка установки

Запустите `Demo.cmd` для выпуска примера в `Workspace/issue`. Профили из `Start.cmd` включают `draw`, `check`, `autofix`, `preview` и `batch`.

В DWG и DXF CADBereit использует установленные в Windows шрифты GOST B Italic и GOST 2.304 тип А. Если шрифта нет, используется Arial. Шрифты ГОСТ в архив не входят. Встроенный экспорт PDF использует DejaVu Sans. [Настройка листов](docs/SHEETS.md).

| Клиент | Файл в рабочей папке |
| --- | --- |
| Codex | `.codex/config.toml` |
| Claude Code, Claude Desktop | `.mcp.json`, `Profiles/claude_desktop_config.json` |
| Gemini CLI, Cursor | `.gemini/settings.json`, `.cursor/mcp.json` |
| GitHub Copilot в VS Code | `Profiles/vscode/mcp.json` |
| OpenCode, другие клиенты MCP | `opencode.json`, `Profiles/launch.json` |

CADBereit создаёт файлы локально. Подключённый ИИ-сервис может получить текст задания, данные чертежа и ответы инструментов. Проверьте его настройки перед работой с закрытыми материалами.

## Языки

По умолчанию используется русский. Английский запуск через `Start-EN.cmd` и `Demo-EN.cmd` создаёт отдельную папку `Workspace-EN`. В командной строке доступны `cadbereit --lang en --help` и `cadbereit --lang ru --help`. Переменная `CADBEREIT_LANG` задаёт язык справки и описаний инструментов MCP и HTTP.

Текст на листе задают модель и стиль. Для английского оформления возьмите [пример](examples/room-en.ap) и [стиль](styles/en-arch.json). Смена языка интерфейса сохраняет исходные подписи. Часть сообщений геометрического ядра и подробных справочников пока доступна только на русском.

## Что входит в сборку

| Возможность | Где посмотреть |
| --- | --- |
| Размеры, разрезы, площади и связи между объектами | [Кабинет](examples/room.ap) и [два этажа](examples/two_storey.ap) |
| Оборудование, воздуховоды, фасонные части и ведомости | [Сеть с расходами воздуха](examples/airflow.ap) и [лист из AutoCAD](docs/samples/airflow.pdf) |
| Нумерация листов и заполнение основных надписей | [Альбом](examples/album.ap) и [продолжение](examples/continuation.ap) |
| Поиск объектов и редактирование копии внешнего DWG | [Работа с AutoCAD](docs/AUTOCAD-EDIT.md) |
| 248 команд AutoCAD MCP Pro 1.7.0 через дополнительный модуль | [Установка и режимы](docs/CAD.md) |

Публичная библиотека содержит 13 учебных блоков и три формы штампа. Расходы в примере вентиляции заданы вручную. Перед выпуском проверьте инженерные расчёты и оформление листов по требованиям проекта.

## Сборка из исходников

Понадобятся Rust с поддержкой редакции 2024 и Cargo. При первой сборке Cargo скачает зависимости из `Cargo.lock`, если их ещё нет в кэше. Выполняйте команды из корня проекта в Bash или PowerShell 7.

```sh
cargo build --locked --release -p cadbereit
./target/release/cadbereit doctor
./target/release/cadbereit inspect examples/room.ap --id room1 --query area
./target/release/cadbereit eval examples/room.ap --set W=7200 --out run/wide.aproj
./target/release/cadbereit inspect run/wide.aproj --id room1 --query area
./target/release/cadbereit issue run/wide.aproj --dir run/room
./target/release/cadbereit issue examples/airflow.ap --set Q1=420 --dir run/air
```

На Windows команда сборки создаёт `cadbereit.exe`. [Инструкция для DWG, AutoCAD и упаковки Windows](docs/BUILD.md).

## Правка DWG и управление AutoCAD

Команда `autocad sheets` и одноимённое действие инструмента MCP `autocad` создают и проверяют рамки формы 3 на подготовленных бумажных листах. Они также заполняют атрибуты AP_STAMP_F3, продолжают нумерацию и выпускают единый PDF выбранных листов. Для режима нужны полный AutoCAD, шрифт GOST2304A.ttf, Python с pywin32 и для печати pypdf. [Настройка и пример задания](docs/AUTOCAD-EDIT.md).

Дополнительный инструмент MCP `autocad` поддерживает 22 операции, включая замену текста и атрибутов, изменение геометрии, вставку блоков и простановку размеров. Пакеты исполняются на копии и проверяются повторным открытием. В AutoCAD 2027 проверены правки DWG, переключение листов и изменение масштаба вида. Для пакетных правок через COM используйте [отдельный сеанс на каждый файл](docs/CAD.md).

Для этого режима нужны Windows x64, работающий AutoCAD и отдельный [адаптер COM](adapters/autocad/CADBereitAcad.csproj). Команды для .NET 8 SDK из корня проекта после сборки Rust.

```powershell
dotnet publish adapters/autocad/CADBereitAcad.csproj -c Release -o target/release/autocad
./target/release/cadbereit.exe autocad status
./target/release/cadbereit.exe autocad help
```

Дополнительный каталог из 248 команд подключается через `--cad`. Для него нужны [зависимости Python](adapters/cad/requirements.txt). Для управления открытым документом добавьте `--cad-com`. Подробности в [руководстве](docs/CAD.md).

[AutoCAD MCP Pro 1.7.0](https://github.com/U-C4N/Autocad-MCP) · Umutcan Edizsalan · [MIT](adapters/cad/LICENSE)

## Проверки и документация

```sh
cargo test --workspace --locked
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

В Windows добавьте `.exe` к пути программы. Эти проверки используют Python 3.11 или новее и Node.js 22 или новее.

- [Просмотр и черчение в Studio](docs/STUDIO.md)
- [Ведомости, работа с DWG/DXF и источники идей](docs/REFERENCE.md)

- [Язык модели и запросов](docs/LANGUAGE.md)
- [Листы и основные надписи](docs/SHEETS.md)
- [Как работать с заданием](docs/AGENT.md)
- [Архитектура](docs/ARCHITECTURE.md)
- [Программные интерфейсы](api/README-RU.md)

## Добровольная поддержка

Все функции CADBereit доступны бесплатно. У проекта нет платных модулей и подписок. Поддержать разработку можно добровольным взносом любой суммы.

У AutoCAD и сторонних сервисов ИИ свои условия использования.

## Лицензия

Лицензия собственного кода проекта пока не выбрана. Условия сторонних компонентов приведены в [отдельном перечне](docs/THIRD_PARTY.md).
