# FontLister.wlx
## Памятка разработчику

### Плагин

Требования: Total Commander ≥ 10, Windows ≥ 10 (как у NFOLister).  
Язык — Rust. Сборки 32 бита (`FontLister.wlx`) и 64 бита (`FontLister.wlx64`).

Формат файла определяется по первым байтам, а не по расширению. Расширение нужно только Lister (строка обнаружения) и для различия PFM / FNT.

| Формат | Признак | Чем читается |
| --- | --- | --- |
| TTF, OTF | `00 01 00 00`, `true`, `OTTO` | read-fonts |
| TTC, OTC | `ttcf` | read-fonts |
| WOFF | `wOFF` | wuff → sfnt → read-fonts |
| WOFF2 | `wOF2` | wuff → sfnt → read-fonts |
| DFONT | заголовок resource fork | свой разбор (`src/font/dfont.rs`) → ресурсы `sfnt` → read-fonts |
| PFB, PFA | `80 01`, `%!PS-AdobeFont`, `%!FontType1` | FreeType |
| PFM | версия `0x0100`, размер = длина файла | свой разбор (`src/font/pfm.rs`) + PFB рядом через FreeType |
| FON | `MZ` | FreeType |
| FNT | версия `0x0200` / `0x0300` | FreeType |

Строка обнаружения: `TTF OTF TTC OTC WOFF WOFF2 FON FNT PFB PFM DFONT`.  
Если файл не читается, плагин отказывается, и Lister пробует другие плагины или свой просмотр.

Type 1: рядом с PFB ищется PFM или AFM с тем же именем (регистр не важен). Он подключается к шрифту в FreeType: так появляется кернинг. Открыт PFM — ищется PFB (или PFA) с тем же именем. PFB не найден — показываются только данные PFM.

### Библиотеки

| Крейт | Для чего | Лицензия |
| --- | --- | --- |
| `read-fonts` 0.47 (googlefonts/fontations) | таблицы OpenType, коллекции, таблица `name` | MIT OR Apache-2.0 |
| `wuff` 0.2 | WOFF и WOFF2 → sfnt (порт google/woff2) | MIT |
| `freetype-rs` 0.38, фича `bundled` | Type 1, FON, FNT. FreeType 2.13.2 собирается из исходников вместе с libpng и zlib | MIT (обёртка); FreeType — FTL или GPLv2 |
| `windows-sys` 0.59 | Win32 API | MIT OR Apache-2.0 |

FreeType по лицензии FTL требует строку благодарности в документации — см. README, раздел Acknowledgements.

### Сборка

GitHub Actions:  
- `.github/workflows/prerelease.yml` — ручной запуск, архив сборки;
- `.github/workflows/release.yml` — релиз.

Проверки в workflow: тесты, экспорт функций (`dumpbin`), ресурс версии.

FreeType собирается компилятором C из Visual Studio (`cl.exe`), рантайм C — статически (`+crt-static`), отдельный Visual C++ Redistributable не нужен.

`freetype-sys` 0.23 с фичей `bundled` собирает libpng с путём `-I libz-sys/src/zlib`. Этой папки нет в пакете на crates.io, поэтому на Windows `zlib.h` не находится (на Linux берётся системный). Шаг workflow «zlib headers for the bundled FreeType» передаёт компилятору путь к исходникам zlib из крейта `libz-sys` (`CFLAGS_<цель>=-I…`). Для локальной сборки на Windows — то же самое вручную: `set CFLAGS_x86_64_pc_windows_msvc=-I%USERPROFILE%\.cargo\registry\src\<index>\libz-sys-<версия>\src\zlib`.

Локально: `cargo build --release --target i686-pc-windows-msvc` (нужны Rust и Visual Studio Build Tools).  
Проверка разбора шрифтов на любой системе: `cargo test`; текст вкладки Info для файла: `cargo run --example dump -- <файл> [номер начертания]`.

### `.ini` и настройки

Расположение `FontLister.ini` — как в NFOLister:

1. В первую очередь, в папке плагина, рядом с `.wlx`.
2. Во вторую очередь, рядом с `wincmd.ini`, путь читается в `%COMMANDER_INI%`.

Если плагин не находит `FontLister.ini`, то создаёт его копированием из `FontLister.sample.ini` по одному из перечисленных путей.

Чтение и запись своим кодом (`src/inifile.rs`), UTF-8 с BOM, CRLF — как в NFOLister.

Ключи:

| Секция | Ключ | Значение |
| --- | --- | --- |
| Preferences | UITheme | `tc` / `light` / `dark` |
| Preferences | Language | `eng` или имя файла в `langs` |
| Preferences | Font, FontSize | шрифт интерфейса; пусто — шрифт сообщений Windows |
| Preferences | DebugLog | `1` — журнал в `%TEMP%\FontLister.log` |
| Info | TitleSize | размер заголовка вкладки Info, пункты (6–96), по умолчанию 18 |
| Cache | Tab | последняя вкладка; пишется при закрытии окна |

### Папки репозитория

- `docs` — памятка, README на других языках.
- `config` — настроечные файлы для вкладок (Tester и др.). В пакет попадают все файлы, кроме `README.md`.
- `langs` — переводы интерфейса.

### Вкладки

1. Specimen
2. Glyphs
3. Coverage
4. Info
5. Tester
6. Settings
7. About

### Вкладка Info

Заголовок — Family + Style шрифтом интерфейса, размер из `[Info] TitleSize`.

Секции и откуда берутся значения (sfnt):

| Поле | Источник |
| --- | --- |
| Family, Style, Version, Full name, Postscript name | name 1, 2, 5, 4, 6 |
| Glyphs | `maxp.numGlyphs` |
| Faces | число шрифтов в файле (TTC/OTC, DFONT, FON) |
| Creation date | `head.created` (UTC) |
| Description, Designer, Manufacturer | name 10, 9, 8 |
| Vendor | `OS/2.achVendID` |
| Designer URL, Vendor URL | name 12, 11 |
| Copyright, Trademark, License URL, License | name 0, 7, 14, 13 |
| Embedding | `OS/2.fsType` |
| Format | таблицы контуров (`glyf`, `CFF `, `CFF2`), `fvar`, цветные таблицы, обёртка файла |
| Kerning | таблица `kern` или фича `kern` в GPOS |
| OpenType Features | теги из GSUB и GPOS, по алфавиту, без повторов |
| Language Support | таблица `meta` (dlng), иначе кодовые страницы Windows из `OS/2.ulCodePageRange` |

Из записей `name` выбирается: Windows English (US) → Windows English (любой) → Unicode → Mac English → любая.  
Пустые поля не показываются. Многострочное значение — в рамке. Адрес `http(s)://` — ссылка.

Tech Specs: таблица `name` целиком по порядку, каталог таблиц, затем `head`, `hhea`, `vhea`, `maxp`, `OS/2`, `post`, `cmap`, `fvar`, `GSUB`, `GPOS`, `gasp`, `meta`, `DSIG`, `COLR`, `CPAL`.

Type 1, FON, FNT: данные FreeType (`FT_Get_PS_Font_Info`, `FT_Get_WinFNT_Header`), PFM — свой разбор.

Копирование: Ctrl+C — вся вкладка текстом; правая кнопка — значение, строка, секция, всё, открыть ссылку. Поиск Lister (F7) ищет по строкам вкладки Info.

### Клавиши

- Ctrl+Tab / Ctrl+Shift+Tab — следующая / предыдущая вкладка.
- Ctrl+PgDn / Ctrl+PgUp — следующее / предыдущее начертание (TTC, OTC, DFONT, FON).
- ↑ ↓ PgUp PgDn Home End, колесо — прокрутка вкладки Info.

### Переводы интерфейса

Механизм как в NFOLister: `langs\<код>.lng`, ключ `[Preferences] Language`. Встроен английский; шаблон `langs/template.lng` создаётся тестом `cargo test write_lang_files -- --ignored`. Русский — позже.

### Заметки Claude

**06.12 — версия 0.1.0: каркас и вкладка Info.**

Сделано:
- каркас WLX (экспорт функций, ini, языки, тема TC, клавиатурная ловушка — из NFOLister);
- разбор форматов: TTF, OTF, TTC, OTC, WOFF, WOFF2, DFONT, PFB/PFA (+ PFM/AFM рядом), PFM, FON, FNT;
- вкладка Info по схеме владельца; остальные вкладки — заглушка «not ready», About — версия и библиотеки;
- полоса вкладок и меню начертаний — свои (рисуются плагином), чтобы тёмная тема выглядела одинаково.

Проверено на Linux (`cargo test`, 28 тестов):
- TTF (DejaVu Sans), WOFF и WOFF2 из него, OTF (Nimbus Sans), TTC (Noto Sans CJK, 10 начертаний), PFA с AFM (кернинг), PFM + PFB, DFONT (собран тестом), FNT (собран тестом, читается через FreeType);
- значения DejaVu Sans совпали с fontTools 4: дата создания, число глифов, список фич, кодовые страницы.

Не проверено:
- сборка FreeType компилятором MSVC — проверит первый запуск Actions;
- окно плагина в Total Commander: рисование, прокрутка, тёмная тема, клавиши, Quick View;
- FON (настоящий файл из `C:\Windows\Fonts`) и векторные FON: FreeType векторные шрифты Windows не читает — такой файл уйдёт обратно в Lister;
- настоящий файл DFONT (тест — на собранном файле).

На подтверждение:
- заголовок: «Family Style» через пробел (например, «DejaVu Sans Book»);
- Language Support: пока кодовые страницы Windows (`OS/2`) или `meta`. Предложение: позже — по набору символов языков из Hyperglot (Apache-2.0, ~780 языков);
- пустые поля скрываются;
- лицензия плагина не выбрана: зависимости допускают MIT, Apache-2.0 или GPL.

**06.12 — первая сборка в Actions упала.** `freetype-sys`: `pngstruct.h: Cannot open include file: 'zlib.h'`. Сам FreeType скомпилировался (ошибка C одна, в `png.c`). Исправлено шагом workflow «zlib headers for the bundled FreeType» (см. «Сборка»). Не проверено до следующего запуска Actions.
