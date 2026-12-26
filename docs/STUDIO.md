# CADBereit Studio 0.4.0

[English](#english) · [Инструменты агента](REFERENCE.md) · [Язык модели](LANGUAGE.md)

## Запуск

Распакуйте архив Windows x64 в отдельную папку и запустите **`CADBereit.exe`**. Редактор открывается в браузере. В режиме EXE локальный сервер завершит работу примерно через 12 секунд после закрытия последней вкладки, дождавшись конца выполняемых операций. Ключ `--en` включает английский интерфейс, `--autocad` включает поддержку правок через AutoCAD. Команда `Start.cmd` нужна только для создания рабочей папки агента.

Варианты `Studio.cmd` и `Studio-EN.cmd` показывают консоль с адресом `http://127.0.0.1` и случайным портом. Если браузер не открылся, скопируйте полный адрес из окна запуска. В этом режиме сервер работает, пока открыто окно консоли. Чтобы закончить, закройте вкладку и нажмите Ctrl+C в консоли.

* Studio работает локально. В поставку с Node.js входит проверенная Windows-сборка среды. Для облегчённой поставки без встроенного Node.js нужен установленный Node.js 22 или новее.
* Для чтения и выпуска DWG нужен 64-разрядный .NET Runtime с поддержкой .NET 8 или более новой версии. Для DXF и PDF достаточно ядра CADBereit.
* `Studio-AutoCAD.cmd` и `Studio-AutoCAD-EN.cmd` дополнительно включают сохранение некоторых правок в существующий DWG. Эти команды проверяют подпись AutoCAD Core Console, установленного на компьютере. Поддержка проверена в AutoCAD 2027 с русскими сообщениями. Приложение не открывает активный документ AutoCAD.

## Попробуйте за несколько минут

1. При запуске откроется фланец A. Выберите слой или изолируйте его. На вкладке «Объекты» найдите `CIRCLE`. Измените радиус и в разделе «Экспорт» сохраните копию DXF.
2. Вернитесь к исходному примеру через справку. Нажмите «Сравнить» и выберите вторую версию примера. Найдите четыре новых, два удалённых и четыре изменённых объекта. Выбирайте строки, чтобы перейти к ним. Переключите «До», «Наложение» и «После».
3. Выйдите из сравнения и откройте «Таблицы». Для сводной ведомости выберите сразу `studio/Flange-A.dxf` и `studio/Flange-B.dxf`. В модели двух файлов 176 объектов верхнего уровня. Можно оставить только повторяющиеся группы и выгрузить CSV.
4. Нажмите «Создать» и выберите шаблон помещения или альбом на двух листах. Измените ширину. Раскройте поля основной надписи и укажите номер первого листа `07`. Постройте модель, откройте листы через нижний список и проверьте номера `07` и `08`.
5. Сохраните `APROJ` для продолжения работы. Экспорт DXF, DWG и PDF даёт отдельные результаты. Исходный сценарий `AP` позволяет редактировать команды вручную.

## План этажа

Откройте **Создать → План этажа** или нажмите **Shift+N** в окне просмотра. Можно начать с подготовленного этажа, очистить перегородки кнопкой «Пустой контур» или загрузить [демонстрационный проект](../examples/floor-studio.ap). Наружные стены располагаются снаружи от заданных внутренних размеров. Координаты отсчитываются в миллиметрах от левого нижнего внутреннего угла.

1. Выберите комнату мышью или через список «Объект». Задайте номер и название. Команда «Разделить по X» ставит вертикальную перегородку, «Разделить по Y» горизонтальную. Концы упираются в грани ограждающих стен.
2. Выберите перегородку. Перетащите её с шагом 50 мм или введите координату оси. Чтобы убрать перегородку, сначала объедините её дочерние комнаты. При объединении удаляются проёмы этой перегородки, сохраняются название и номер комнаты слева или снизу. Отмена и повтор доступны кнопками или через Ctrl+Z и Ctrl+Y.
3. Выберите стену и добавьте окно или дверь. Задайте ширину, высоту, расположение и при необходимости сторону петель или подоконник. Привязка центра задаётся по оси здания, вдоль выбранной стены. Если проём целиком выше или ниже горизонтального сечения на 1200 мм, он отмечен пунктиром в редакторе и отсутствует на печатном плане.
4. Переместите зелёную метку разреза либо задайте X разреза в «Параметрах этажа». Там же выберите полные подписи, одни номера или план без подписей. В редакторе сохраняются подсказки для выбора комнат.
5. Нажмите «К модели». Проверьте поля основной надписи и нажмите «Построить». Через нижний список откройте листы с планом, разрезом и фасадом, ведомостями помещений и проёмов. Площадь определяется ядром по внутренним граням. Для проверки печати откройте PDF.

Визуальный режим рассчитан на прямоугольный этаж с ортогональными перегородками, до 8 комнат и 13 проёмов. Ограничения редактора по минимальному чистому размеру 800 мм и отступу от проёмов 60 мм служат для построения геометрии. Это не нормативные требования. Предупреждение о проходах проверяет только связь помещений через двери с наружным входом. Пересечение зон открывания оценивается по охватывающим прямоугольникам. Проверяйте вручную эвакуацию, доступность, конструкции и инженерные решения.

Сохраните APROJ и при следующем открытии выберите редактирование модели и «Править план». Программа сохраняет заполненные поля альбома. Если вручную изменить формулы или добавить объекты за пределами поддерживаемого набора, доступна работа с исходным AP. Визуальный режим открывается только при точном восстановлении кода. При сборке английского сценария Studio выбирает профиль `styles/en-arch.json` по стандартному объявлению альбома. Для CLI используйте `--style styles/en-arch.json`. В APROJ хранится собственный стиль.

## Выпуск комплекта

После построения модели выберите **Экспорт → Весь комплект ZIP**. Команда запускает тот же выпуск `issue`, что и CLI. При наличии адаптера в имени будет `-dwg.zip`. Если адаптер недоступен, Studio явно сообщит об этом и предложит `-dxf.zip`. Ошибка при записи DWG останавливает выпуск. Для внешнего DWG или DXF без проекта предусмотрен отдельный экспорт копии.

* `model.aproj` и `model.ap` содержат проект и исходный сценарий. В APROJ входят также стиль и встроенные ресурсы. Учитывайте это при передаче другим людям.
* `model.dxf`, при наличии адаптера `model.dwg`, `sheets.pdf` и изображения `sheets/01.png` и последующих листов пригодятся для просмотра.
* `tables/` содержит ведомости в UTF-8 CSV с разделителем «точка с запятой». В `manifest.json` показано соответствие файлов листам и ведомостям. В `report.json` находятся показатели и предупреждения. При наличии проверок добавляется `requirements.md`.
* `SHA256SUMS` содержит контрольные суммы всех остальных файлов. Размер данных до сжатия ограничен 64 МиБ. Обязательно просмотрите все листы перед передачей.

## Черчение с нуля

Нажмите N или выберите «Создать» и «Начертить с нуля». Единицы эскиза в миллиметрах. Указывайте точки мышью или вводите каждую в поле внизу и нажимайте Enter. Для проверки нарисуйте прямоугольник от `0,0` до `@220,130`, затем окружность с центром `36,65` и радиусом `20`. Размер X требует две опорные точки и третью точку на уровне размерной линии.

| Ввод | Результат |
| --- | --- |
| `20,30` | Абсолютная точка |
| `12,5; 8,25` | Десятичные запятые, координаты разделены точкой с запятой |
| `@15*2,-20` | Относительное смещение |
| `@30<90` | Отложить 30 мм под углом 90 градусов к оси X |
| `12.5` после выбора центра | Радиус окружности |

Для дуги выберите центр, начальную точку и направление конца против часовой стрелки. Орто действует на указатель, точный ввод имеет приоритет. F3 переключает привязки, F8 переключает Орто. Сетка 1 мм округляет координаты указателя вне точек привязки. Зелёный квадрат показывает точную привязку к центру, вершине, середине отрезка или крайней точке окружности.

Нажмите V для выбора. Проведите синюю рамку слева направо, чтобы захватить объекты целиком. Зелёная пунктирная рамка справа налево также захватывает пересечённые объекты. Кнопка «Добавлять» объединяет выборки. Shift с щелчком или рамкой меняет состояние попавших в выборку объектов. Ctrl+A над рабочим полем выбирает весь эскиз. Перемещайте вид средней кнопкой мыши или двумя пальцами.

Чтобы перенести или скопировать выбранную группу, укажите базовую и конечную точки. Delete удаляет выбранные объекты. Одна отмена возвращает всю группу. Для полилинии выберите завершение без замыкания или замыкание. Нажмите Esc для сброса незаконченного построения. При выходе с изменениями Studio спросит, нужно ли их отбросить.

«К модели» передаёт эскиз в редактор AP. Заполните штамп и нажмите «Построить». Ядро создаёт собственные объекты размеров для DXF и DWG. Проверьте собранный лист перед печатью. Для возврата к эскизу откройте параметры и выберите «Править эскиз». Изменённый вручную сценарий доступен для графической правки, только если его можно без потерь восстановить из примитивов эскиза.

### Блоки и повторяющиеся детали

1. Выберите контур детали вместе с отверстиями и нажмите **K** или «Создать блок». Для нового блока подходят отрезки, полилинии, окружности и дуги слоя контура. Оси, размеры, надписи и вложенные вставки оставьте вне выборки. Максимум 128 примитивов и 480 вершин полилиний на блок.
2. Укажите короткое имя, например `Планка_1`, и базовую точку мышью или координатами. Выбранные элементы заменит одна вставка без сдвига геометрии. Имя может содержать до 30 русских или английских букв, цифр и знаков подчёркивания. Первый символ должен быть буквой или цифрой.
3. Нажмите **B** и «В эскизе», выберите свою деталь, укажите угол и новые точки вставки. Сохраните APROJ. При следующем открытии вкладка покажет нестандартные блоки, которые используются в этом эскизе. Чтобы править отдельные элементы, выберите нужную вставку и нажмите «Разобрать». Другие вставки не изменятся.

Нажмите B в эскизе. В каталоге 13 встроенных блоков. Выберите карточку, нажмите «Вставить» и задайте точку. Один блок можно поставить несколько раз, задавая поворот в градусах. В модели и в экспортированном DWG это вставки с общим определением.

Для внешнего блока нажмите «Из чертежа» или «Загрузить DXF или DWG». Если единицы не определены, выберите их вручную и проверьте размер в мм. Допускаются плоские отрезки, окружности, дуги и полилинии с прямыми участками. Подходящие вложенные вставки преобразуются в одно определение с сохранением базовой точки. Ограничения на определение составляют 128 примитивов и 480 вершин полилиний. Студия пропускает неподдерживаемые определения. Атрибуты, исходные цвета, динамические параметры и внешние связи при переносе геометрии не сохраняются.

### Точное редактирование эскиза

Выберите объект мышью либо нажмите V и укажите номер в списке. «Изменить» или E открывает свойства и доступные операции. Пунктир показывает исходный объект. Сплошная линия показывает результат. Одна отмена убирает всю операцию.

* Изменяйте координаты и вершины, радиусы, углы, подписи, слой контура или оси. Для параллельного отрезка положительное смещение направлено влево от начала к концу. Для выпуклого замкнутого контура, окружности и дуги положительное смещение направлено наружу.
* Для поворота укажите центр и угол. Для зеркальной копии нужны две точки оси. Прямоугольный массив использует шаг X и Y. Полный круговой массив учитывает исходный объект и не повторяет его в точке 360 градусов.
* Если у отрезка есть пересечения, можно убрать интервал между границами или удлинить конец до ближайшей границы. Надписи и размеры в поиске границ не участвуют.
* Привязка к пересечениям использует математические отрезки и круговые дуги, включая окружности и подходящие участки полилиний. В плотной области рассматриваются до 64 участков рядом с указателем. Для разделения близких точек увеличьте масштаб.

## Изменить внешний файл

### Дорисовать в модели

1. Откройте самостоятельный DWG или DXF и перейдите в «Модель». Нажмите **L** или кнопку с карандашом. Выберите доступный слой. Для прицельного ввода нажмите Enter, укажите `X,Y`, `@ΔX,ΔY` или `@длина<угол`. Работают привязки. Все числа относятся к единицам исходного файла.
2. Пока нет начатой цепочки, выберите инструмент на панели или с клавиатуры. **L** задаёт отрезок, **R** прямоугольник, **P** полилинию, **C** окружность, **A** дугу, **T** текст, **B** блок. Для окружности после центра можно ввести только радиус. Для дуги укажите центр, начало и направление к концу. Угол откладывается против часовой стрелки.
3. Клавиша **X** задаёт горизонтальный размер, **Y** вертикальный. Выберите две исходные точки и третьей задайте положение размерной линии. Если хотя бы два распознанных размера модели имеют одинаковую высоту надписи и нет конфликтующих значений, Studio может предложить её для новых размеров. Пустое поле высоты оставляет настройку стиля. В DWG вид окончательно формирует AutoCAD.
4. Клавиша Backspace отменяет точку. Enter завершает полилинию, кнопка «Замкнуть» создаёт замкнутый контур. Esc сначала сбрасывает незавершённое построение, затем возвращает выбор. При вводе текста в поле клавиши редактируют его содержимое.

Для [набора правок через агента или CLI](REVISIONS.md) выгрузите `*.revise.json` из меню экспорта. Предложение содержит хеш исходника, список операций и имя файла. В сравнении Studio восстанавливает DXF по сохранённому предложению. Для выбора исправленного DWG в качестве базы сначала сохраните проверенную копию через AutoCAD.

### Выбор, перенос и массивы

В режиме выбора **V** рамка слева направо выделяет объекты целиком, справа налево захватывает пересечения. Shift меняет состав выбора. Для нескольких подходящих объектов доступны общий сдвиг и перенос на другой слой. Выбрав отрезок или лёгкую полилинию, потяните синюю точку или задайте её координаты в свойствах. Shift при перетаскивании ограничивает направление по оси. Для окружности можно потянуть за центр или за точку радиуса.

Выделите один или несколько плоских объектов в модели и нажмите **R**. В режиме «Вдоль вектора» задайте количество новых копий и шаг по X и Y. У прямоугольного массива число строк и столбцов включает исходную позицию. У кругового массива задайте центр, число позиций и угол, при необходимости отключите поворот копий. Оранжевый пунктир показывает исходную геометрию, зелёные линии показывают копии. Программа проверяет, не совпадут ли копии с простой геометрией того же типа на том же слое. При совпадении измените шаг или центр массива. Одна отмена убирает весь массив.

Массив создаёт отдельные объекты со свойствами слоя. Подходят отрезки, окружности, дуги, прямолинейные полилинии без ширины и статические вставки с единым положительным масштабом. Атрибуты, XDATA и группы не копируются. Состав местных блоков проверяется с учётом вложенных ссылок. Ограничения на введённые данные приведены в [описании правок](REVISIONS.md).

### Перенос в эскиз

Команда «Скопировать в эскиз» на панели свойств создаёт отдельную плоскую модель из выделения, слоя или всей геометрии DWG или DXF. Перед переносом проверьте единицы, сводку и список пропущенных объектов. В эскиз попадут проекции XY отрезков, окружностей, дуг, полилиний и совместимых вставок в масштабе 1 без пользовательских атрибутов. Скрытые идентификаторы собственных блоков эскиза пересоздаются. Криволинейные участки полилиний станут отдельными дугами. Слои сводятся к контуру и осям.

Линейные размеры по X и Y создаются по исходным точкам и положению размерной линии. Studio пропускает наклонные размеры и заменённые значения. Обычный однострочный TEXT сохраняет содержание и угол. Шрифт и оформление меняются, поэтому проверьте выравнивание надписей. Начальная высота рассчитывается из масштаба и ограничивается диапазоном от 1,5 до 20 мм на бумаге. Выберите надпись и нажмите **E** для изменения высоты, поворота и текста. Если нужно сохранить структуру существующего файла, используйте правки на панели свойств и экспорт копии.

Открывайте DWG или текстовый DXF через «Открыть» либо перетащите файл. Колесо меняет масштаб, перетаскивание смещает вид. F показывает весь чертёж. D измеряет расстояние, A измеряет площадь полигона. Измерения на листе даны в бумажных единицах. Для длины реальной детали выберите модель.

* Для простых объектов доступны радиус окружности или дуги, текст и высота TEXT, атрибуты блока и перенос по ΔX, ΔY. Доступность полей зависит от типа объекта и блокировки слоёв. Перенос не перестраивает соединения соседних объектов. Ctrl+Z и Ctrl+Y перемещают по истории правок.
* Для DXF редактор меняет выбранные поля и при необходимости добавляет новые записи и определения размеров. Проверяется новая копия с сохранением прежних идентификаторов. Неоднозначные правки отклоняются.
* Для DWG обычный запуск позволяет скачать предложение `*.revise.json`. Для совместимого набора операций также можно получить отдельный пакет `*.edits.json` с `dry_run=true` для [ObjectDBX](AUTOCAD-EDIT.md).
* В режиме с AutoCAD выберите «Копия DWG через AutoCAD». Подтвердите доверие к исходному файлу. Core Console обрабатывает временную копию. Studio проверяет результат после повторного открытия, состав объектов, распознанные поля, именованные блоки и нулевой итог AUDIT. Сбой блокирует выдачу копии. Этот режим ограничен поддерживаемыми двумерными объектами. Для переноса блока с атрибутами используйте адаптер ObjectDBX. Открывайте в AutoCAD только доверенные файлы.
* Для ведомости штампов откройте сохранённый DWG или DXF без активных правок. В «Таблицы» выберите «Атрибуты», имя блока и пустой бланк. Заполните только изменяемые поля, сохраните UTF-8 CSV и загрузите его. Проверьте старые и новые значения до записи. Сохраняйте номера с ведущими нулями как текст. Пустая ячейка пропускается. Для удаления значения такой бланк не предназначен.

## Что важно проверять

Просмотр двумерный. Типы без поддерживаемой геометрии перечисляются в проверке. Сложные виды, ассоциативность, пользовательские объекты, прокси, нестандартные штриховки и шрифты могут отличаться в AutoCAD. Сравнение по идентификаторам рассчитано на редакции одного чертежа. При перезаписи AutoCAD может пересоздать вспомогательные блоки размеров. Проверяйте размерные числа и размещение на листе. Результат AUDIT не подтверждает инженерные расчёты и соответствие нормативам.

Studio принимает до 8 МиБ DWG, до 16 МиБ текстового DXF в UTF-8 или APROJ и до 256 КиБ AP или CSV. Раскодированный DXF тоже ограничен 16 МиБ. В сводной таблице до 16 файлов и 64 МиБ входных данных. Эскиз допускает до 512 объектов, в одной партии правок до 256 операций. Сеанс хранит правки в памяти вкладки. Скачайте проект или копию перед закрытием.

## English

Extract the Windows x64 build and start `Studio-EN.cmd`. The browser connects only to a local 127.0.0.1 server. Keep its console open until you have downloaded your work. Stop it with Ctrl+C. The package can include Node.js. For a build without it, install Node.js 22 or later. DWG requires the x64 .NET runtime, version 8 or later. The optional `Studio-AutoCAD-EN.cmd` checks the installed Autodesk-signed Core Console and enables saving selected edits to a DWG copy.

1. Open the flange demo. Isolate a layer, measure with D or A, then compare it to revision B. There are four additions, two removals and four modifications. Tables can group both files by layer, type and block. The shared filter keeps groups found in multiple files.
2. Create a model from a template or press N for a blank sketch. Enter points by clicking or typing `x,y`, `@dx,dy` or `@length<angle`. F3 toggles snap. F8 toggles orthogonal tracking. Use the Select tool to move, copy or delete geometry. Confirm the sketch, edit title fields and build the drawing.
3. Switch between model and sheets using the bottom selector. Save APROJ to resume, AP for a standalone source script, DXF and DWG for CAD, and PDF for sheet review. A manually edited sketch remains editable as AP. The visual editor reopens scripts it can reconstruct exactly.
4. To update attributes, open a standalone DWG or DXF with no pending edits, choose Tables, Attributes and download a blank UTF-8 register. Keep identifiers intact and fill only changed cells. Review old and new values. The default DWG export is a SHA-256-bound dry-run JSON request.
5. In AutoCAD mode, confirm a trusted DWG to save a checked copy. Core Console reopens and audits it. Studio checks the exposed entity fields and named definitions. It rejects unsupported or uncertain edits. An audit does not validate design intent. Inspect complex views, dynamic blocks, fonts and the final sheet in AutoCAD.

The viewer is 2D and currently accepts up to 8 MiB DWG, 16 MiB UTF-8 DXF or APROJ, and 256 KiB AP or CSV. The decoded DXF limit is 16 MiB. Tables accept up to 16 files and 64 MiB total. Keep measurement units separate between model and paper space. Save your changes before leaving the tab.

### Edit an existing model

Open an independent file and select Model. Press **L** to draw on an existing layer. With no pending points, press L, R, P, C, A, T or B for line, rectangle, polyline, circle, arc, text or a local static block. Pick points or type coordinates. Enter a radius after the centre of a circle. Use **X** or **Y** for a linear dimension, then pick two extension origins and a third point for the dimension line. Studio can suggest the common text height of existing model dimensions. Clear the height for the style default. Escape clears a pending construction and exits the tool on the next press.

Press **V** to select. Drag right for window selection or left for a crossing. Use Shift to change the selection. Move a blue grip, enter exact vertex coordinates or assign a group to another layer. Press **R** on supported planar geometry for a row, grid or circular array. Preview the independent ByLayer copies before applying. Studio blocks duplicates of supported geometry on the same layer. Adjust the centre or spacing to resolve them. One Undo reverses the array. See [the revision guide](REVISIONS.md#english) to run a Studio proposal from the CLI or use MCP.

### Floor editor

Choose **Create → Floor plan** or press **Shift+N** in the viewer. Start with the sample or clear the partitions using Empty shell. Width and depth are clear inside dimensions. Pick a room to name or split it, a wall to add an opening, or an opening to adjust its size, hinge and direction. Coordinates are absolute millimetres from the inside southwest corner. Drag partitions, openings or the green section marker in 50 mm increments. Enter exact values in the side panel. Dividing along X makes a vertical partition. Dividing along Y makes a horizontal partition.

The editor supports a rectangular floor, orthogonal partitions, up to 8 rooms and 13 openings. The 800 mm clear room and 60 mm edge limits are editor constraints. Swing warnings use bounding rectangles. Reachability checks only the network of doors from exterior entrances. Engineering and regulatory review remain necessary. Dashed openings lie outside the plan cut at 1200 mm. Choose the printed room labels and build the model to create a plan, section, elevation and two schedules on three A3 sheets. Keep the APROJ to resume editing.

**Export → Full drawing set ZIP** calls the engine's issue command. The archive includes AP, APROJ with assets, DXF, DWG when the adapter is available, a PDF, sheet images, CSV schedules when present, a report, a manifest and SHA-256 checksums. If the DWG adapter is unavailable, the filename ends in `-dxf.zip` and Studio displays a warning. A conversion failure stops the export. Uncompressed size is limited to 64 MiB. Check the report and every sheet before sharing. For English Studio models built from AP on the command line, pass `--style styles/en-arch.json`. Saved projects retain their own styles.

### Sketch tools

Press **V** and drag right to enclose objects or left to include crossings. **Add to selection** combines sets. Hold Shift to toggle hits. Ctrl+A selects all when the canvas has focus. Move, copy and delete operate on the set with a single undo. Pan with the middle mouse button or two fingers.

Select up to 128 outline primitives with up to 480 total polyline vertices. Press **K**, enter a short name and pick or enter a base point. The selection becomes a single insert. Press **B** and choose **In sketch** to place more copies. APROJ retains blocks used in the sketch. Explode converts selected custom inserts back into editable geometry, leaving other instances intact.

Double-click `CADBereit.exe` for a local browser session. Pass `--en` for English and `--autocad` for native edits. The EXE launcher shuts down its server about 12 seconds after the last tab closes, once pending operations finish. Console scripts stay open until stopped.

Copy to sketch in the model properties makes an independent XY drawing from a selection, layer or the entire model. Verify the source units and omission counts. Compatible inserts must be unit scale and have no user attributes. Internal sketch block identifiers are regenerated. Curved polyline segments are split out as arcs. Layers map to outline and axes. X/Y dimensions are reconstructed from extension points and the dimension line. Angled dimensions and overridden values are skipped. Plain single-line TEXT keeps its value and rotation. Verify the new font and alignment. Text height is limited to 1.5 to 20 mm on paper. Select a label and press **E** to adjust its text, angle and height. To preserve an existing file structure, use the direct property edits and export a copy.

Press B in the sketch to search 13 built-in symbols, reuse a compatible block in the current drawing or load another DWG or DXF. Check the source units. Insertion points and rotations are retained, and copies reuse a block definition. Imported planar lines, arcs, circles, straight polylines and compatible nested inserts become a single editable definition. Attributes, colours, links and dynamic behaviour do not transfer. The limits are 128 primitives and 480 polyline vertices per definition.

Press V, select an item on the drawing or by number, then press E or choose Modify. Review the dashed original and solid result before applying. Edit coordinates, radii, angles, layers or text. Rotate, mirror, offset, create rectangular or polar arrays, trim a line between intersections or extend it to the next boundary. Positive offsets expand convex polygons and circular shapes, and shift lines to the left. A single undo reverses the entire operation. Exact intersection snaps use up to 64 nearby line segments and circular curves per view. Zoom in on crowded details.

## Запуск из исходников

Сборка адаптеров DWG, проверка и упаковка описаны в [BUILD.md](BUILD.md).

```powershell
cargo build --locked --release -p cadbereit
node studio/server.mjs --exe target/release/cadbereit.exe --check
node studio/server.mjs --exe target/release/cadbereit.exe --lang ru --open
```

Для необязательного режима AutoCAD добавьте `--autocad` или `--core "полный путь к accoreconsole.exe"`. На Linux можно проверить Studio с ядром без расширения `.exe`. Уберите `--open` и откройте выведенный адрес вручную. В Windows-сборке для проверки без браузера доступны `Studio.cmd --check` и `Studio-AutoCAD.cmd --check`.
