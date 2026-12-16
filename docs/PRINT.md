# Печать примеров на А3 / Printing the A3 examples

[Русский](../README.md) · [English](../README.en.md)

Листы PDF напечатаны из DWG через AutoCAD 2027. Для просмотра PDF достаточно обычной программы чтения. В PDF встроены оба используемых шрифта. Для редактирования DWG без подмены шрифтов нужны установленные GOST B Italic (`GOST_B_Italic.ttf`) для чертежей и GOST 2.304 type A (`GOST2304A.ttf`) для основной надписи.

The PDFs are AutoCAD 2027 plots of the accompanying DWG files. Both fonts are embedded in the PDFs. Install the two fonts above before editing DWG files. The repository does not distribute font installers.

| Пример / Sample | PDF | DWG |
| --- | --- | --- |
| Мастерская / Workshop | [PDF](samples/workshop.pdf) | [DWG](samples/workshop.dwg) |
| Стояки В1 и К1 / Water and drainage | [PDF](samples/water.pdf) | [DWG](samples/water.dwg) |
| Расход воздуха / Airflow | [PDF](samples/airflow.pdf) | [DWG](samples/airflow.dwg) |
| Кабинет / Office | [PDF](samples/room-en.pdf) | [DWG](samples/room-en.dwg) |

## Как получить эти листы

Для мастерской используйте CADBereit 0.1.0 и [основу из четырёх видов в плане и одного разреза](../examples/workshop-plan.ap). При выпуске [модуль мастерской](../tools/spds_workshop.py) добавляет ниши, сантехнические приборы, вытяжку, четыре контура отопления и канализацию. Узлы выводятся через дополнительные видовые экраны. Положение приборов и размеры систем заданы для этого учебного примера. Тепловой, гидравлический и аэродинамический расчёты в него не входят.

Для остальных примеров используйте исходные файлы из этого репозитория. [Модуль печати](../tools/spds_examples.py) формирует листы и проверяет выравнивание надписей. Для В1 и К1 [отдельный сценарий](../tools/spds_water.py) берёт от кабинета только настройки бумаги.

Для примеров использованы поля 20 мм слева и 5 мм с остальных сторон, основная надпись 185 × 55 мм и марки осей диаметром 9 мм. Ориентир для оформления [ГОСТ Р 21.101-2026](https://protect.gost.ru/gost/details/17bc12e8-6579-4145-b141-56855e772e7f), разделы 5.2, 5.3, 5.4 и приложения Е, Ж. Примеры учебные. Авторы, подписи, согласования и стадия оставлены пустыми. Расчёт систем и экспертиза соответствия нормам не проводились.

## Reproduce the sheets

Use CADBereit 0.1.0 with workshop-plan.ap for the four workshop sheets. The workshop module adds the plumbing fixtures, exhaust recess, four heating circuits and drainage to the base plans. Details use additional viewports into the same model. These examples illustrate drafting conventions only. No engineering sizing or compliance review is included.

Use Python 3.10 or later with `ezdxf` 1.4.5 and `fontTools`. Run from the repository root with the CADBereit executable on PATH. Supply the two fonts from the same directory using `--font` with the path to `GOST2304A.ttf` if they are outside the default Windows fonts directory. Choose unused output names.

```sh
cadbereit issue examples/workshop-plan.ap --dir run/base-workshop
cadbereit issue examples/airflow.ap --dir run/base-airflow
cadbereit eval examples/room-en.ap --style styles/en-arch.json --out run/room-en.aproj
cadbereit issue run/room-en.aproj --dir run/base-office
python tools/spds_examples.py workshop run/base-workshop run/workshop.dxf
python tools/spds_examples.py airflow run/base-airflow run/airflow.dxf
python tools/spds_examples.py room-en run/base-office run/office.dxf
python tools/spds_examples.py water run/base-office run/water.dxf
```

For DWG output add `--dwg-adapter "path/to/bin/windows-x64/dwg/CADBereitDwg.dll"` to a print command. Use the adapter from the release or build it with .NET 8. Plot the layouts in tab order at 1:1, ISO full bleed A3 landscape, using object lineweights. Regenerate the sheets from the model after changes to dimensions or schedules.

Для DWG соберите конвертер из текущих исходников. Для независимой проверки используйте LibreDWG 0.15.

```sh
dotnet build adapters/dwg/CADBereitDwg.csproj -c Release
python tools/spds_examples.py workshop run/base-workshop run/checked.dxf --dwg-adapter adapters/dwg/bin/Release/net8.0/CADBereitDwg.dll
dwg2dxf --as r2018 -o run/reread.dxf run/checked.dwg
python tests/workshop_plan.py run/checked.dxf run/reread.dxf
```

## Выравнивание текста / Text alignment

[Обработчик текста](../tools/spds_text.py) можно использовать отдельно для копии DXF. Указывайте фактические имена стилей и соответствующие файлы TTF. Он пересчитывает точку начала строки, оставляет опору выравнивания на месте и повторно открывает результат для проверки. Поддерживаются однострочные TEXT, ATTDEF и ATTRIB с выравниванием, в том числе в блоках. Многострочный текст, FIT, ALIGNED и надписи с базовой точкой слева остаются без изменений. После печати проверьте, помещаются ли надписи в отведённые ячейки.

Use the standalone alignment command on a fresh DXF copy. Supply the actual font assigned to each style. The tool preserves justification anchors, updates single-line origins and checks them after reopening. It skips multiline, FIT, ALIGNED and baseline-left text. It does not choose new label positions or detect all visual collisions.

```powershell
python tools/spds_text.py input.dxf aligned.dxf --font AP=C:/Windows/Fonts/GOST_B_Italic.ttf --font AP_GOST_A=C:/Windows/Fonts/GOST2304A.ttf
python tests/spds_text.py
```
