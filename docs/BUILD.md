# Сборка CADBereit 0.3.0

[English](#english) · [Интерфейс Studio](STUDIO.md) · [API](../api/README-RU.md)

Пользователю готовой сборки достаточно распаковать архив и открыть `CADBereit.exe`. Команды ниже предназначены для каталога с исходным кодом. В Windows используйте PowerShell 7 x64, Rust с поддержкой редакции 2024 и компоновщик MSVC. Проверьте, что Cargo использует стандартный каталог `target`. Для запуска Studio из исходников нужен Node.js 22 или новее. Для тестов и упаковки нужен Python 3.11 или новее.

## Ядро и Studio

```powershell
cargo build --locked --release -p cadbereit
cargo test --locked --workspace
./target/release/cadbereit.exe doctor
node tests/sketch.mjs
node tests/batch.mjs
node tests/edits.mjs
node tests/pattern.mjs
python tests/revision.py ./target/release/cadbereit.exe
python tests/revise_mcp.py ./target/release/cadbereit.exe
python tests/modern.py ./target/release/cadbereit.exe
node tests/symbols.mjs
node tests/snap.mjs
node tests/construction.mjs
node tests/reuse.mjs
node tests/floor.mjs
node tests/floor_engine.mjs ./target/release/cadbereit.exe
node tests/studio.mjs ./target/release/cadbereit.exe
node studio/server.mjs --exe ./target/release/cadbereit.exe --check
```

В Linux уберите расширение `.exe`. Если нужные зависимости уже загружены, можно добавить `--offline` к командам Cargo. Для запуска редактора замените `--check` на `--open` в Windows или откройте адрес из консоли вручную.

Чтобы проверить работающий локальный сервер, передайте его адрес в `python tests/batch_ui.py http://127.0.0.1:PORT/ run/blocks`, заменив `PORT` номером порта из консоли. Нужны Playwright для Python и установленный Edge. Выберите новый каталог для результата. Флаг `--dwg` добавит проверку экспорта DWG. В тесте создаётся собственная деталь и проверяется повторное открытие APROJ с двумя вставками одного блока.

`cargo build -p cadbereit` создаёт ядро `cadbereit.exe` и модуль запуска `cadbereit-studio.exe`. В ZIP второй файл получает имя `CADBereit.exe`. Для значка Windows и номера версии нужен `rc.exe` из Windows SDK в окружении сборки. После распаковки проверьте `CADBereit.exe --check`. Скрипт `tests/launcher.py` с путём к распакованному комплекту проверяет контрольные суммы и управление вкладками. Для этого теста нужны Edge и Playwright.

## DWG и AutoCAD

Для независимой проверки создаваемых DXF используйте `python tests/additions.py ./target/release/cadbereit.exe` с ezdxf 1.4.5. В запущенной Studio укажите фактический адрес в `$url`, абсолютный путь к локальному AutoCAD Core Console в `$core` и к собранному `cadbereit.exe` в `$exe`. Тесты интерфейса рассчитаны на Python Playwright с установленным Edge. Используются временные тестовые файлы.

```powershell
python tests/pattern_ui.py $url $exe
python tests/inplace_ui.py $url $exe --core $core
python tests/external_ui.py $url $core
node tests/studio_core.mjs $exe $core
```

Сервер для двух проверок `--core` и `external_ui` запустите в режиме `--autocad`. Для полного теста CLI и MCP в упакованной версии передайте `external_ui.py` дополнительный параметр `--cli` с абсолютным путём к `bin/windows-x64/cadbereit.exe` из распакованного архива.

Штатная сборка адаптеров использует .NET SDK 8 x64. Адаптер чтения и записи файлов использует ACadSharp 3.8.67. Для него AutoCAD не требуется. Второй адаптер подключает API установленного AutoCAD в Windows.

```powershell
dotnet publish adapters/dwg/CADBereitDwg.csproj -c Release -o target/release/dwg
dotnet publish adapters/autocad/CADBereitAcad.csproj -c Release -o target/release/autocad
./target/release/cadbereit.exe doctor --dwg
node tests/studio.mjs ./target/release/cadbereit.exe --dwg
```

Для автономной сборки адаптеров можно использовать входящие в исходники `adapters/dwg/build-local.ps1` и `adapters/autocad/build-local.ps1` с параметром `-Destination`. Им нужны новые каталоги назначения, .NET Runtime 8 x64 и Roslyn из PowerShell 7.7. Скопируйте только проверенную `ACadSharp.dll` из пакета Windows в `bin/windows-x64/dwg/` исходников. Скрипт проверяет SHA-256 по [уведомлению о компонентах](THIRD_PARTY.md).

## Переносимый архив

При подготовке публичного архива можно убрать локальные пути из диагностических строк Rust. Выполняйте пересборку в отдельном сеансе PowerShell из корня проекта. Параметры действуют для этого процесса Cargo и не меняют глобальную конфигурацию.

```powershell
$homeCargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME ".cargo" }
$prefixes = @("--remap-path-prefix=$((Get-Location).Path)=CADBereit", "--remap-path-prefix=$homeCargo=cargo")
$env:CARGO_ENCODED_RUSTFLAGS = $prefixes -join [char]31
cargo build --locked --release -p cadbereit
```

Расположите официальный [архив Node.js для Windows x64](https://nodejs.org/dist/v24.24.0/node-v24.24.0-win-x64.zip) в каталоге сборки. Файл результата должен быть новым.

```powershell
python tools/package_windows.py --exe target/release/cadbereit.exe --dwg target/release/dwg --autocad target/release/autocad --node-zip node-v24.24.0-win-x64.zip --out CADBereit-Windows-x64-0.3.0.zip
```

Без `--node-zip` скрипт собирает облегчённый вариант. Команды Studio будут искать установленный `%ProgramFiles%\nodejs\node.exe`. Скрипт сверяет версии, контрольные суммы и состав поставки, создаёт временный DWG и проверяет его повторным чтением. Проверка протокола второго адаптера отклоняет некорректный запрос до обращения к COM. В ZIP находится `SHA256SUMS` для проверки файлов после распаковки.

При выпуске из Git используйте `python tools/package_source.py --out CADBereit-Source-0.3.0.zip`. Собираются файлы из индекса Git с актуальным содержимым на диске. Перед выпуском проверьте список изменений. Для новых файлов и локальных сборок предусмотрен явный список `--include-list`, один путь относительно корня проекта в строке.

## English

The command blocks above build the Rust core, run the tests, publish the optional .NET 8 adapters and assemble a Windows x64 ZIP, in that order. Run them from the source directory in PowerShell 7. Use a Rust 2024 toolchain, MSVC linker, Node.js 22+, Python 3.11+ and the .NET 8 SDK. The DXF and PDF workflow needs neither adapter. If Cargo dependencies are cached, add `--offline`. In Linux, remove `.exe` from the core commands.

For offline Windows builds with PowerShell 7.7 and the x64 .NET 8 runtime, the two `build-local.ps1` scripts accept new output folders via `-Destination`. The DWG script checks the hash of `bin/windows-x64/dwg/ACadSharp.dll` copied from a compatible distribution. The full ZIP embeds the verified Node.js runtime and its license. Omitting `--node-zip` requires Node.js under Program Files. Run `Studio-EN.cmd --check` from the unpacked distribution for a local DXF test. The packaging script tests DWG generation and readback without touching an AutoCAD session.
