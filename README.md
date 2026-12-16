![CADBereit](docs/cadbereit.svg)

**Русский** · [English](README.en.md)　 | 　[Скачать для Windows x64](https://github.com/bit-mp3/CADBereit/releases/download/v0.1.0/CADBereit-Windows-x64-0.1.0.zip) · [Посмотреть PDF](docs/samples/workshop.pdf) · [Открыть DWG](https://raw.githubusercontent.com/bit-mp3/CADBereit/main/docs/samples/workshop.dwg)

# CADBereit для AutoCAD

**Опишите чертёж в чате и получите редактируемый DWG.** Подключите CADBereit к Claude, Codex, Gemini или GitHub Copilot через MCP. Агент разберёт задание, а CADBereit построит планы, разрезы и инженерные сети, расставит размеры и соберёт листы.

> Расширь [кабинет](examples/room.ap) до 7200 мм. Окно оставь по центру. Обнови площадь, план и оба разреза. Отдай DWG и PDF.

Площадь изменится с 24 до 28,8 м². Окно переместится вместе с серединой стены. Размеры и разрезы обновятся из той же модели.

**Два способа работы**

* **С открытым AutoCAD** агент ищет объекты, меняет подписи и атрибуты блоков, правит геометрию на копии DWG и проверяет результат после повторного открытия.
* **Без AutoCAD** CADBereit строит новый чертёж по сценарию и выпускает DWG, DXF и PDF. Сценарий можно запускать из командной строки без ИИ.

## Примеры чертежей

В [комплекте «Мастерская»](docs/samples/workshop.pdf) четыре листа А3. На планах совпадают стены, проёмы и перегородки. Узлы крупным планом показывают те же объекты модели. Блоки и размеры можно редактировать в AutoCAD.

[Скачать DWG](https://raw.githubusercontent.com/bit-mp3/CADBereit/main/docs/samples/workshop.dwg) · [Открыть PDF](docs/samples/workshop.pdf) · [Исходный план](examples/workshop-plan.ap) · [Сборка листов](docs/PRINT.md)

[Водоснабжение и канализация](docs/samples/water.pdf) · [Расходы воздуха](docs/samples/airflow.pdf) · [Кабинет на английском](docs/samples/room-en.pdf)

## Быстрый запуск на Windows

1. Распакуйте [CADBereit 0.1.0](https://github.com/bit-mp3/CADBereit/releases/download/v0.1.0/CADBereit-Windows-x64-0.1.0.zip) в отдельную папку с правом записи.
2. Запустите `Start.cmd`. В папке `Workspace` появятся примеры и профили для подключения агентов.
3. Запустите `Demo.cmd` и откройте `sheets.pdf` в новом каталоге `Workspace/issue/demo-*`. Рядом будут модель, DXF, отчёт и изображения листов.

Для DWG нужен **.NET Runtime 8 x64**. Адаптер уже входит в сборку. Генерация DXF, PDF и PNG работает локально без AutoCAD, облачных сервисов и ключей ИИ. Работа с открытым документом в AutoCAD подключается отдельно.

В DWG и DXF CADBereit использует установленные в Windows шрифты GOST B Italic и GOST 2.304 тип А. Если шрифта нет, используется Arial. Шрифты ГОСТ в архив не входят. Встроенный экспорт PDF использует DejaVu Sans. [Настройка листов](docs/SHEETS.md).

## Подключение ИИ-агента

Откройте `Workspace` в клиенте и подключите сервер `cadbereit`. Агент читает вложенное задание и выбирает действия. CADBereit выполняет их, возвращает измерения, изображения и файлы. Уточните у агента, какие данные он принял из задания и что требует проверки.

> Открой examples/room.ap, задай ширину 7200 мм и проверь площадь. Покажи план и два разреза, затем сохрани комплект в issue/office01.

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

На Windows команда сборки создаёт cadbereit.exe.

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
```

Для команд Python в Windows добавьте `.exe` к пути программы. Эти три проверки используют стандартную библиотеку Python 3.11 или новее.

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
