# Сторонние компоненты

Готовые сборки содержат библиотеку Rust и перечисленные зависимости из Cargo.lock. Пакеты перечислены для всех целевых платформ. Оригинальные файлы лицензий находятся в каталоге licenses.

## Включённые ресурсы

- Вариант поставки Windows со встроенной средой [Node.js 24.24.0](https://nodejs.org/dist/v24.24.0/) содержит `node.exe` и полное уведомление `bin/windows-x64/studio/LICENSE` из официального архива Windows x64. При упаковке сверяются контрольные суммы архива и исполняемого файла. В исходниках среды нет.

- AutoCAD MCP Pro 1.7.0. Copyright (c) 2026 Umutcan Edizsalan. [Лицензия MIT](../adapters/cad/LICENSE). В комплекте модули Python, рецепты и пять DXF. Бинарные DWT исключены. Исправления команд для отрезков подключает CADBereit при запуске COM. Зависимости Python устанавливаются отдельно.

- [Стандартная библиотека Rust](../licenses/rust/COPYRIGHT-library.html) и сопутствующие уведомления из дистрибутива rustc 1.100.1.
- [DejaVu Sans](../assets/LICENSE_DEJAVU). Встроенный шрифт PDF, SVG и растровых превью. В DXF и DWG стили ссылаются на системный шрифт `arial.ttf`, сам файл Arial не распространяется.
- [ACadSharp 3.8.67](https://www.nuget.org/packages/ACadSharp/3.8.67). Дополнительный локальный адаптер .NET 8. Автор Albert Domenech, Copyright (c) 2026 по метаданным NuGet. [Лицензия MIT из комплекта](../adapters/dwg/LICENSE-ACadSharp.txt). SHA256 файла ACadSharp.dll для net8.0 равен 096e161485c821ff900653e07fd453c7337de9c5fb4d2750923545ce76571349.
- Дополнительные библиотеки пользователя не входят в комплект Share. Права на их блоки и формы остаются у правообладателей.
- Учебная библиотека мебели создана в рамках проекта. В комплекте исходников её геометрия описана в `tools/furniture.py`. Образец решётки для проверки вложенных блоков находится в `tests/nested.py`. Два демонстрационных фланца Studio создаёт `tools/studio_fixture.py`.

## Архитектурный ориентир и средства проверки

Из документации [Sculta 0.4.6](https://github.com/omprakashthakur/sculta/tree/00e82449f6bc806a746f0d839e329c84250fed1c) использованы идеи интерфейса и организации ядра. Ядро CADBereit реализовано самостоятельно. Код Sculta не включён в поставку.

LibreDWG, ezdxf, Shapely, Poppler, pypdf, MCP Python SDK, pyparsing, QEMU, Alpine Linux и компиляторы применялись для сборки и проверок. Дистрибутивы этих инструментов в архив не включены. Облегчённая сборка Studio использует установленный в Windows Node.js. Встроенный сервер MCP написан на Rust.

## Зависимости Cargo

| Пакет | Версия | Лицензия из Cargo | Тексты |
|---|---|---|---|
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | [LICENSE-0BSD](../licenses/adler2-2.0.1/LICENSE-0BSD) [LICENSE-APACHE](../licenses/adler2-2.0.1/LICENSE-APACHE) [LICENSE-MIT](../licenses/adler2-2.0.1/LICENSE-MIT) |
| ambient-authority | 0.0.2 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](../licenses/ambient-authority-0.0.2/COPYRIGHT) [LICENSE-APACHE](../licenses/ambient-authority-0.0.2/LICENSE-APACHE) [LICENSE-Apache-2.0_WITH_LLVM-exception](../licenses/ambient-authority-0.0.2/LICENSE-Apache-2.0_WITH_LLVM-exception) [LICENSE-MIT](../licenses/ambient-authority-0.0.2/LICENSE-MIT) |
| arrayref | 0.3.9 | BSD-2-Clause | [LICENSE](../licenses/arrayref-0.3.9/LICENSE) |
| arrayvec | 0.7.9 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/arrayvec-0.7.9/LICENSE-APACHE) [LICENSE-MIT](../licenses/arrayvec-0.7.9/LICENSE-MIT) |
| base64 | 0.22.1 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/base64-0.22.1/LICENSE-APACHE) [LICENSE-MIT](../licenses/base64-0.22.1/LICENSE-MIT) |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/bitflags-2.13.2/LICENSE-APACHE) [LICENSE-MIT](../licenses/bitflags-2.13.2/LICENSE-MIT) |
| block-buffer | 0.12.3 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/block-buffer-0.12.3/LICENSE-APACHE) [LICENSE-MIT](../licenses/block-buffer-0.12.3/LICENSE-MIT) |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT | [LICENSE-APACHE](../licenses/bytemuck-1.25.2/LICENSE-APACHE) [LICENSE-MIT](../licenses/bytemuck-1.25.2/LICENSE-MIT) [LICENSE-ZLIB](../licenses/bytemuck-1.25.2/LICENSE-ZLIB) |
| cap-primitives | 4.0.3 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](../licenses/cap-primitives-4.0.3/COPYRIGHT) [LICENSE-APACHE](../licenses/cap-primitives-4.0.3/LICENSE-APACHE) [LICENSE-Apache-2.0_WITH_LLVM-exception](../licenses/cap-primitives-4.0.3/LICENSE-Apache-2.0_WITH_LLVM-exception) [LICENSE-MIT](../licenses/cap-primitives-4.0.3/LICENSE-MIT) |
| cap-std | 4.0.3 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](../licenses/cap-std-4.0.3/COPYRIGHT) [LICENSE-APACHE](../licenses/cap-std-4.0.3/LICENSE-APACHE) [LICENSE-Apache-2.0_WITH_LLVM-exception](../licenses/cap-std-4.0.3/LICENSE-Apache-2.0_WITH_LLVM-exception) [LICENSE-MIT](../licenses/cap-std-4.0.3/LICENSE-MIT) |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/cfg-if-1.0.5/LICENSE-APACHE) [LICENSE-MIT](../licenses/cfg-if-1.0.5/LICENSE-MIT) |
| cpufeatures | 0.3.2 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/cpufeatures-0.3.2/LICENSE-APACHE) [LICENSE-MIT](../licenses/cpufeatures-0.3.2/LICENSE-MIT) |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/crc32fast-1.5.6/LICENSE-APACHE) [LICENSE-MIT](../licenses/crc32fast-1.5.6/LICENSE-MIT) |
| crypto-common | 0.2.2 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/crypto-common-0.2.2/LICENSE-APACHE) [LICENSE-MIT](../licenses/crypto-common-0.2.2/LICENSE-MIT) |
| digest | 0.11.3 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/digest-0.11.3/LICENSE-APACHE) [LICENSE-MIT](../licenses/digest-0.11.3/LICENSE-MIT) |
| errno | 0.3.15 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/errno-0.3.15/LICENSE-APACHE) [LICENSE-MIT](../licenses/errno-0.3.15/LICENSE-MIT) |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/fdeflate-0.3.7/LICENSE-APACHE) [LICENSE-MIT](../licenses/fdeflate-0.3.7/LICENSE-MIT) |
| flate2 | 1.1.11 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/flate2-1.1.11/LICENSE-APACHE) [LICENSE-MIT](../licenses/flate2-1.1.11/LICENSE-MIT) |
| fs-set-times | 0.20.4 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](../licenses/fs-set-times-0.20.4/COPYRIGHT) [LICENSE-APACHE](../licenses/fs-set-times-0.20.4/LICENSE-APACHE) [LICENSE-Apache-2.0_WITH_LLVM-exception](../licenses/fs-set-times-0.20.4/LICENSE-Apache-2.0_WITH_LLVM-exception) [LICENSE-MIT](../licenses/fs-set-times-0.20.4/LICENSE-MIT) |
| hybrid-array | 0.4.16 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/hybrid-array-0.4.16/LICENSE-APACHE) [LICENSE-MIT](../licenses/hybrid-array-0.4.16/LICENSE-MIT) |
| i_float | 5.0.0 | MIT | [LICENSE](../licenses/i_float-5.0.0/LICENSE) |
| i_key_sort | 0.12.0 | MIT | [i_key_sort-0.12.0-LICENSE](../licenses/i_key_sort-0.12.0/i_key_sort-0.12.0-LICENSE) |
| i_overlay | 9.3.0 | MIT OR Apache-2.0 | [i_overlay-9.3.0-LICENSE-MIT](../licenses/i_overlay-9.3.0/i_overlay-9.3.0-LICENSE-MIT) |
| i_shape | 5.0.0 | MIT | [LICENSE](../licenses/i_shape-5.0.0/LICENSE) |
| i_tree | 0.20.0 | MIT | [LICENSE](../licenses/i_tree-0.20.0/LICENSE) |
| io-extras | 0.19.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](../licenses/io-extras-0.19.1/COPYRIGHT) [LICENSE-APACHE](../licenses/io-extras-0.19.1/LICENSE-APACHE) [LICENSE-Apache-2.0_WITH_LLVM-exception](../licenses/io-extras-0.19.1/LICENSE-Apache-2.0_WITH_LLVM-exception) [LICENSE-MIT](../licenses/io-extras-0.19.1/LICENSE-MIT) |
| io-lifetimes | 2.0.4 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](../licenses/io-lifetimes-2.0.4/COPYRIGHT) [LICENSE-APACHE](../licenses/io-lifetimes-2.0.4/LICENSE-APACHE) [LICENSE-Apache-2.0_WITH_LLVM-exception](../licenses/io-lifetimes-2.0.4/LICENSE-Apache-2.0_WITH_LLVM-exception) [LICENSE-MIT](../licenses/io-lifetimes-2.0.4/LICENSE-MIT) |
| io-lifetimes | 3.0.2 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](../licenses/io-lifetimes-3.0.2/COPYRIGHT) [LICENSE-APACHE](../licenses/io-lifetimes-3.0.2/LICENSE-APACHE) [LICENSE-Apache-2.0_WITH_LLVM-exception](../licenses/io-lifetimes-3.0.2/LICENSE-Apache-2.0_WITH_LLVM-exception) [LICENSE-MIT](../licenses/io-lifetimes-3.0.2/LICENSE-MIT) |
| ipnet | 2.12.3 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/ipnet-2.12.3/LICENSE-APACHE) [LICENSE-MIT](../licenses/ipnet-2.12.3/LICENSE-MIT) |
| itoa | 1.0.19 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/itoa-1.0.19/LICENSE-APACHE) [LICENSE-MIT](../licenses/itoa-1.0.19/LICENSE-MIT) |
| libc | 0.2.191 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/libc-0.2.191/LICENSE-APACHE) [LICENSE-MIT](../licenses/libc-0.2.191/LICENSE-MIT) |
| libm | 0.2.16 | MIT | [LICENSE.txt](../licenses/libm-0.2.16/LICENSE.txt) |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](../licenses/linux-raw-sys-0.12.1/COPYRIGHT) [LICENSE-APACHE](../licenses/linux-raw-sys-0.12.1/LICENSE-APACHE) [LICENSE-Apache-2.0_WITH_LLVM-exception](../licenses/linux-raw-sys-0.12.1/LICENSE-Apache-2.0_WITH_LLVM-exception) [LICENSE-MIT](../licenses/linux-raw-sys-0.12.1/LICENSE-MIT) |
| log | 0.4.35 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/log-0.4.35/LICENSE-APACHE) [LICENSE-MIT](../licenses/log-0.4.35/LICENSE-MIT) |
| maybe-owned | 0.3.4 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/maybe-owned-0.3.4/LICENSE-APACHE) [LICENSE-MIT](../licenses/maybe-owned-0.3.4/LICENSE-MIT) |
| memchr | 2.8.4 | Unlicense OR MIT | [COPYING](../licenses/memchr-2.8.4/COPYING) [LICENSE-MIT](../licenses/memchr-2.8.4/LICENSE-MIT) [UNLICENSE](../licenses/memchr-2.8.4/UNLICENSE) |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 | [LICENSE](../licenses/miniz_oxide-0.8.9/LICENSE) [LICENSE-APACHE.md](../licenses/miniz_oxide-0.8.9/LICENSE-APACHE.md) [LICENSE-MIT.md](../licenses/miniz_oxide-0.8.9/LICENSE-MIT.md) [LICENSE-ZLIB.md](../licenses/miniz_oxide-0.8.9/LICENSE-ZLIB.md) |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 | [LICENSE](../licenses/miniz_oxide-0.9.1/LICENSE) [LICENSE-APACHE.md](../licenses/miniz_oxide-0.9.1/LICENSE-APACHE.md) [LICENSE-MIT.md](../licenses/miniz_oxide-0.9.1/LICENSE-MIT.md) [LICENSE-ZLIB.md](../licenses/miniz_oxide-0.9.1/LICENSE-ZLIB.md) |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/once_cell-1.21.4/LICENSE-APACHE) [LICENSE-MIT](../licenses/once_cell-1.21.4/LICENSE-MIT) |
| png | 0.18.1 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/png-0.18.1/LICENSE-APACHE) [LICENSE-MIT](../licenses/png-0.18.1/LICENSE-MIT) |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/proc-macro2-1.0.107/LICENSE-APACHE) [LICENSE-MIT](../licenses/proc-macro2-1.0.107/LICENSE-MIT) |
| quote | 1.0.47 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/quote-1.0.47/LICENSE-APACHE) [LICENSE-MIT](../licenses/quote-1.0.47/LICENSE-MIT) |
| rustix | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](../licenses/rustix-1.1.6/COPYRIGHT) [LICENSE-APACHE](../licenses/rustix-1.1.6/LICENSE-APACHE) [LICENSE-Apache-2.0_WITH_LLVM-exception](../licenses/rustix-1.1.6/LICENSE-Apache-2.0_WITH_LLVM-exception) [LICENSE-MIT](../licenses/rustix-1.1.6/LICENSE-MIT) |
| rustix-linux-procfs | 0.1.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [COPYRIGHT](../licenses/rustix-linux-procfs-0.1.1/COPYRIGHT) [LICENSE-APACHE](../licenses/rustix-linux-procfs-0.1.1/LICENSE-APACHE) [LICENSE-Apache-2.0_WITH_LLVM-exception](../licenses/rustix-linux-procfs-0.1.1/LICENSE-Apache-2.0_WITH_LLVM-exception) [LICENSE-MIT](../licenses/rustix-linux-procfs-0.1.1/LICENSE-MIT) |
| serde | 1.0.230 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/serde-1.0.230/LICENSE-APACHE) [LICENSE-MIT](../licenses/serde-1.0.230/LICENSE-MIT) |
| serde_core | 1.0.230 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/serde_core-1.0.230/LICENSE-APACHE) [LICENSE-MIT](../licenses/serde_core-1.0.230/LICENSE-MIT) |
| serde_derive | 1.0.230 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/serde_derive-1.0.230/LICENSE-APACHE) [LICENSE-MIT](../licenses/serde_derive-1.0.230/LICENSE-MIT) |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/serde_json-1.0.157/LICENSE-APACHE) [LICENSE-MIT](../licenses/serde_json-1.0.157/LICENSE-MIT) |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/sha2-0.11.3/LICENSE-APACHE) [LICENSE-MIT](../licenses/sha2-0.11.3/LICENSE-MIT) |
| simd-adler32 | 0.3.10 | MIT | [LICENSE.md](../licenses/simd-adler32-0.3.10/LICENSE.md) |
| strict-num | 0.1.1 | MIT | [LICENSE](../licenses/strict-num-0.1.1/LICENSE) |
| syn | 3.0.10 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/syn-3.0.10/LICENSE-APACHE) [LICENSE-MIT](../licenses/syn-3.0.10/LICENSE-MIT) |
| tiny-skia | 0.12.0 | BSD-3-Clause | [LICENSE](../licenses/tiny-skia-0.12.0/LICENSE) |
| tiny-skia-path | 0.12.0 | BSD-3-Clause | [LICENSE](../licenses/tiny-skia-path-0.12.0/LICENSE) |
| ttf-parser | 0.25.1 | MIT OR Apache-2.0 | [LICENSE-APACHE](../licenses/ttf-parser-0.25.1/LICENSE-APACHE) [LICENSE-MIT](../licenses/ttf-parser-0.25.1/LICENSE-MIT) |
| typenum | 1.20.1 | MIT OR Apache-2.0 | [LICENSE](../licenses/typenum-1.20.1/LICENSE) [LICENSE-APACHE](../licenses/typenum-1.20.1/LICENSE-APACHE) [LICENSE-MIT](../licenses/typenum-1.20.1/LICENSE-MIT) |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | [LICENSE-APACHE](../licenses/unicode-ident-1.0.27/LICENSE-APACHE) [LICENSE-MIT](../licenses/unicode-ident-1.0.27/LICENSE-MIT) [LICENSE-UNICODE](../licenses/unicode-ident-1.0.27/LICENSE-UNICODE) |
| windows-link | 0.2.1 | MIT OR Apache-2.0 | [license-apache-2.0](../licenses/windows-link-0.2.1/license-apache-2.0) [license-mit](../licenses/windows-link-0.2.1/license-mit) |
| windows-link | 0.101.0 | MIT OR Apache-2.0 | [license-apache-2.0](../licenses/windows-link-0.101.0/license-apache-2.0) [license-mit](../licenses/windows-link-0.101.0/license-mit) |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 | [license-apache-2.0](../licenses/windows-sys-0.61.2/license-apache-2.0) [license-mit](../licenses/windows-sys-0.61.2/license-mit) |
| windows-sys | 0.101.0 | MIT OR Apache-2.0 | [license-apache-2.0](../licenses/windows-sys-0.101.0/license-apache-2.0) [license-mit](../licenses/windows-sys-0.101.0/license-mit) |
| winx | 0.36.5 | Apache-2.0 WITH LLVM-exception | [LICENSE](../licenses/winx-0.36.5/LICENSE) |
| zlib-rs | 0.6.9 | Zlib | [LICENSE](../licenses/zlib-rs-0.6.9/LICENSE) |
| zmij | 1.0.23 | MIT | [LICENSE-MIT](../licenses/zmij-1.0.23/LICENSE-MIT) |
