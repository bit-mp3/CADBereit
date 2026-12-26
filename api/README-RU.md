# Подключение к CADBereit 0.4.0 из своих программ

В готовой поставке для Windows запустите `Start.cmd`. При работе с исходниками [соберите проект](../docs/BUILD.md) и создайте Workspace командой `./target/release/cadbereit setup --workspace Workspace`.

Язык справки можно выбрать командой `cadbereit --lang en --help` или переменной `CADBEREIT_LANG=ru`. Для англоязычных описаний инструментов REST и MCP запустите HTTP-сервер с параметром `--lang en`. Имена инструментов и формат данных сохраняются.

## Обычная командная строка

Вызовите исполняемый файл на своей платформе с аргументами `issue examples/album.ap --dir issue/album01 --fill job.code=AP-01 --auto-dwg` из каталога Workspace. Используйте отдельные аргументы процесса и не вставляйте текст из чата в команды оболочки. Результат в stdout содержит JSON и массив файлов, ошибки передаются в stderr. Для каждой редакции задавайте новую папку. Для продолжения можно открыть `issue/album01/model.aproj`.

## MCP через стандартные потоки

Профиль `Workspace/Profiles/launch.json` содержит абсолютный путь и массив аргументов. Запустите процесс как дочерний. В каждом сообщении [stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio) одна строка JSON-RPC в UTF-8. Используйте клиентскую библиотеку MCP. В версиях с инициализацией клиент отправляет `initialize` и `notifications/initialized`. Запросите `tools/list`, затем вызывайте `tools/call`.

В старом профиле MCP можно сохранить имя подключения `cadbereit`. Если изменился путь к программе, в поле `command` укажите новый абсолютный путь к `cadbereit.exe` или `cadbereit`. Сохраните аргументы, включая путь к рабочей папке.

- `inspect` возвращает справку, шаблоны, каталог, результаты измерений и проверки. Начните с `{"topic":"environment"}` и `{"topic":"guide"}`.
- `eval` принимает исходный файл через `source` или текст модели и изменений через `code`. Для проверки перед применением используйте `dry_run`. Для изменения существующей ревизии передавайте `expect_rev`.
- `tx` управляет контрольными точками и откатом. `export` записывает отдельные файлы или комплект.
- Для запросов версии 2026-07-28 с `server/discover` и метаданными отдельных вызовов проверьте схему. Если есть параметр `project`, укажите одно имя во всех операциях модели. Одновременно поддерживается до четырёх именованных проектов. Сохраните `.aproj` перед `tx(action="close")`. После перезапуска откройте его по относительному пути.

## JavaScript без HTTP

Для Node.js 22 установленные модули npm не требуются. Создайте `sample.mjs` в корне распакованного архива и запустите `node sample.mjs`.

Адаптер сначала ищет `cadbereit.exe` в Windows или `cadbereit` в Linux в каталоге платформы внутри `bin`, затем в `target/release`. Если исполняемого файла с новым именем нет, адаптер проверяет те же каталоги для прежнего имени `cadbereit`. Для явного выбора передайте путь в `settings({root:"Workspace", exe})`.

```js
import {settings, issue, runBatch} from "./api/native.mjs"
const cfg = settings({root:"Workspace", dwg:true})
const result = await issue(cfg, {
  source:"examples/room.ap", edit:"set W=7200", bundle:"issue/js01", pixels:1600
})
if (!result.ok) throw new Error(JSON.stringify(result))
console.log(result.files)
const measured = await runBatch(cfg, [
  {name:"eval", arguments:{source:"issue/js01/model.aproj"}},
  {name:"inspect", arguments:{id:"room1",query:"area"}}
])
if (!measured.ok) throw new Error("Проверка прервана")
console.log(measured.results[1].area)
```

Для браузера в общем архиве есть [WebAssembly](../docs/ARCHITECTURE.md#библиотека-webassembly). Можно рассчитывать геометрию в памяти и получать DXF. Открывать локальный порт для этого не нужно.

## Локальный REST и Streamable HTTP

В комплекте есть `example.py` для Python 3.10+ и Node.js 22. Запустите `python api/example.py --dwg` из корня комплекта. Скрипт создаёт временный ключ, поднимает локальный сервер, выпускает три листа с нумерацией от 011 и завершает сервер. Имя каталога в Workspace печатается в консоли. В Linux без адаптера можно опустить `--dwg`.

Для постоянного процесса задайте **в окружении процесса** `CADBEREIT_TOKEN` из 32 случайных байтов, закодированных 64 шестнадцатеричными знаками. Передайте этот же секрет локальному клиенту. Не вставляйте его в чат, URL, настройки проекта, журнал или архив. При неверном значении новой переменной сервер завершится с ошибкой. Для запуска из PowerShell можно использовать следующие строки.

```powershell
$env:CADBEREIT_TOKEN = node -e "process.stdout.write(require('node:crypto').randomBytes(32).toString('hex'))"
node api/server.mjs --root Workspace --port 8765 --dwg
```

Сервер запускается только по явной команде. Для завершения нажмите Ctrl+C. Поддерживается только `http://127.0.0.1:8765`, номер порта можно изменить. Все запросы требуют заголовок `Authorization: Bearer <секрет>`. Передавайте JSON в UTF-8 с `Content-Type: application/json`. Удалённое подключение, браузерный CORS для других сайтов, OAuth и публикация в интернет не предусмотрены. Используйте отдельную папку для каждого доверенного оператора. При общем ключе доступа операторы разделяют доступ к проектам.

| Вызов | Результат |
| --- | --- |
| `GET /openapi.json` | Описание локального API. Копия в [openapi.json](openapi.json) |
| `GET /v1/tools` | Схемы пяти инструментов |
| `POST /v1/issue` | Один выпуск с проверками |
| `POST /v1/run` | Последовательность от 1 до 32 вызовов в одном новом процессе |
| `POST /mcp` | MCP через [Streamable HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http) с ответами JSON |

Адреса запросов остались прежними. Если ваш клиент разбирает первую строку запуска, теперь она начинается с `CADBereit http://127.0.0.1:`. При повторной генерации клиента из OpenAPI учитывайте новые имена операций `listCADBereitTools` и `runCADBereitTools`.

Для [правки существующего DXF](../docs/REVISIONS.md) вызовите в `/v1/run` сначала `inspect` с `drawing` и `query="editable()"`. В следующем запросе передайте `revise` с `drawing`, полученным `source_sha256`, массивом `operations` и `dry_run=true`. Для записи замените `dry_run` на `out` с новым именем. Проект `project` не нужен. Режим HTTP не запускает AutoCAD для записи существующего DWG.

Тело для `/v1/issue` можно передать в таком виде.

```json
{"source":"examples/album.ap","edit":"fill(\"job\",code=\"API-01\",start=\"011\")","bundle":"issue/http01","pixels":1600}
```

Вместо `source` разрешён `code` с полным текстом сценария. Для `/v1/run` используйте `{"calls":[{"name":"eval","arguments":{"source":"examples/room.ap"}},{"name":"inspect","arguments":{"id":"room1","query":"area"}}]}`. Пакеты изолированы. При первой ошибке выполнение останавливается с HTTP 422. Уже сохранённые файлы остаются на диске. Лимит тела запроса 1 МиБ. Для REST одновременно допускается два запроса. При HTTP 429 дождитесь завершения предыдущих операций.

Клиенты с [сеансами MCP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) должны сохранять полученный `Mcp-Session-Id` и закрывать сеанс через `DELETE /mcp`. Простаивающие сеансы освобождаются примерно через 10 минут. `GET /mcp` возвращает 405, поток уведомлений SSE отсутствует. Сохраните результаты перед закрытием. Для клиента, которому нужен локальный процесс, используйте stdio.
