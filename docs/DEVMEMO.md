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

**07.12 — версия 0.1.1.0 (номер — по слову владельца).**

Исправлено:
- Падение TC на `Bahnschrift.woff`. Причина: пустое значение name 1 → пустая ячейка таблицы → `DrawTextW` получала длину 0 и висячий указатель пустого `Vec` и падала внутри `user32`. Теперь пустой текст не рисуется, буфер всегда с нулём в конце (`src/gdi.rs`). Проверено по коду; в TC — проверит владелец.
- Family: если name 1 пустое, берётся name 16, затем name 4 (Bahnschrift → «Bahnschrift Regular»). Style: name 2, затем name 17.
- Векторные FON (`modern.fon`, `roman.fon`, `script.fon`): FreeType читает только растровые FNT. Если FreeType отказал, заголовки FNT читаются своим кодом (`src/font/winfnt.rs`: NE, ресурсы FONT, заголовок FNT 1.0/2.0/3.0). В Tech Specs вместо «FreeType» — «Reader: FontLister». Описание модуля FON («FONTRES … : Modern») — в Creator → Description.

Вкладка Info:
- Заголовки H1 (имя шрифта), H2 (секции), H3 (подсекции Tech Specs) настраиваются в `[Info]`: `Hn` = шрифт, размер (pt), насыщенность, вариант; `HnMargin` = поля сверху, снизу (px при 100 %); `HnLightColor`, `HnDarkColor`. Любую часть `Hn` можно пропустить. Значения по умолчанию — в `FontLister.sample.ini`, тест проверяет, что они совпадают со встроенными.
- `small-caps`, `all-small-caps` — синтетические: строчные (или все) буквы прописными, шрифтом 75 % размера. GDI не даёт включить фичу `smcp`. Заголовок с вариантом рисуется в одну строку (без переноса).
- H3: тег таблицы — моноширинный (Consolas) в рамке на сером фоне, затем « · » и расшифровка шрифтом H3.
- `[Info] TitleSize` убран: размер заголовка теперь в `H1`.
- Сворачивание: блок, который на экране длиннее `FoldLines` строк (по умолчанию 2), показывается в рамке и свёрнутым; справа кнопка шеврон (Lucide chevron-down / chevron-up). Градиент от прозрачного к цвету фона — через `AlphaBlend`, от верха первой строки до нижней рамки.
- Таблица `name`: длинные ячейки сворачиваются так же (без рамки). Подряд идущие Font-specific (256 и выше) сворачиваются в одну строку с «…»; в развёрнутом виде кнопка на последней строке группы, линии строк группы кончаются у колонки кнопки.
- Начертания: «Face 3/52» и поле со списком (по щелчку — меню начертаний). Ctrl+PgDn / Ctrl+PgUp останавливаются на первом и последнем.
- General: Unique ID (name 3). Creator: Modification date (`head.modified`).
- Details: Format, Language Support, OpenType Features (без ss/cv), Character Variants, Stylistic Sets, Kerning, Hinting, Units per EM. Hinting: TrueType — есть `fpgm`, `prep` или `cvt `; CFF/CFF2 — в Private DICT есть BlueValues, OtherBlues, StdHW, StdVW, StemSnapH или StemSnapV (`src/font/cff.rs`).
- Tech Specs: сначала Tables, потом name. GSUB/GPOS: колонка Functionality (реестр фич Microsoft, `src/font/features.rs`), колонка Name — если у ssXX/cvXX есть имя в FeatureParams (проверено на шрифте, собранном fontTools: `ss03 · Slanted Hyphen`, `cv01 · Open four`).
- Меню: Copy Subsection — от подзаголовка до следующего.

Пиктограммы: Lucide, текст лицензии — `docs/LICENSE-Lucide.txt` (chevron-down/up взяты Lucide из Feather — MIT; Lucide — ISC). Файл попадает в пакет.

Проверено: 33 теста на Linux; `cargo check --release` x86_64/i686 msvc без предупреждений; файлы владельца (Bahnschrift.woff, три FON) — через `cargo run --example dump`.
Не проверено: рисование в TC (сворачивание, градиент, шевроны, small caps, поле начертаний).

Тестовые FNT: векторные `modern-1.fnt`, `roman-1.fnt`, `script-1.fnt` извлечены из FON владельца (ресурсы FONT). Растровый FNT извлекается так же из любого растрового FON.

**09.12 — версия 0.2.0 (номер — по слову владельца).**

Info:
- Вкладки: Specimen, Coverage, Glyphs, Info, Tester, Settings, About.
- Поле начертаний сдвинуто влево на 8 px; список открывается так, что его правый край совпадает с правым краем поля (`TPM_RIGHTALIGN`).
- Сворачивание поля: только если в значении есть переводы строк или одна строка длиннее 1300 знаков (с пробелами). То же правило для ячеек таблицы `name`.
- Группа Font-specific: в свёрнутом виде нижняя линия до правого края, шеврон по центру строки; в развёрнутом — шеврон на первой строке группы, слева пунктирная линия, нижняя линия последней строки до правого края.
- Отступы страницы: слева 20 px, справа 12 px, сверху 8 px (было 16 / 16 / 16) — как на эскизе владельца.
- H3: рамка вокруг тега таблицы со скруглением 2 px (`RoundRect`).
- Все таблицы Tech Specs — сетки «Property / Value» с шапкой (`Section::fields_to_grids`).
- Tables: в несколько частей рядом (1–4, сколько вмещает ширина), строки идут сверху вниз по частям; у каждой части своя шапка.
- Имена ss/cv на всех языках: «en-US: …», «ru-RU: …» (Windows-записи; Mac-запись — только для языка, которого нет у Windows). Проверено на Monomachus.ttf.

Форматы:
- PFA (`.pfa`) — в строке обнаружения; читался и раньше (по содержимому).
- MacBinary (`.bin` и без расширения): шрифт из ресурсной вилки (`src/font/nfnt.rs`: заголовок, CRC MacBinary II, сигнатура `mBIN`).
- Классические «чемоданы» Mac без расширения (ресурсная вилка в файле): `sfnt` → как DFONT; `POST` (LWFN) → FreeType; `NFNT`/`FONT` → свой разбор растровых шрифтов (имя семейства, размер и стиль — из `FOND`).
- Apple sfnt-wrapped Type 1 (версия sfnt `typ1`, таблица `TYP1`): программа Type 1 без шифрования eexec пересобирается в PFA и открывается FreeType (`src/font/typ1.rs`).
- Строка обнаружения: расширения + `BIN`, `PFA` + проверки содержимого для файлов без расширения: ресурсная вилка (`[0]=0 & [1]=0 & [2]=1 & [3]=0`), MacBinary III (`mBIN` в байте 102), MacBinary II шрифта (тип `LWFN` или `FFIL` в байте 65). Синтаксис — по справке WLX (ListGetDetectString). В TC не проверено.
- Файл читается целиком только после проверки первых 4 КБ: чужие `.bin` и файлы без расширения отклоняются быстро.
- Проверено: все 41 файл из TEST_OLD_FONTS_FOR_SUPPORT открываются (dump).

Glyphs:
- Отрисовка глифов — FreeType (TrueType, CFF, Type 1, растровые FON) в 8-битную маску (`src/render.rs`); NFNT — своим кодом. Векторные FON пока не рисуются: вкладка показывает сообщение.
- Задний буфер окна — 32-битный DIB: маски глифов, сглаженные переключатели и ползунок пишутся прямо в пиксели (`gdi::Canvas`).
- Данные Unicode 17.0 (блоки, имена символов, число назначенных символов в блоке) и HTML-сущности — `data/unicode.z` (266 КБ), собирается `tools/gen_unicode.py`. Лицензии — `docs/LICENSE-Unicode.txt`, `docs/NOTICE-data.txt`.
- Unicode Ranges выкл.: одна таблица «All Glyphs: N» (N — число глифов шрифта): символы по возрастанию кода, затем глифы без кода (на плашке `#номер`). Вкл.: таблица на каждый блок с глифами, «Блок: есть/назначено»; символы вне блоков — «Other code points», глифы без кода — «Unencoded glyphs».
- Not covered: в таблицах блоков добавляются назначенные символы, которых нет в шрифте: ячейка затемнена, символ — Segoe UI, приглушённым цветом.
- Ячейка: ширина = 1,5 × Cell Size, высота глифа = 1,05 × ширина, внизу плашка с кодом. Глиф — по центру (линия ascender–descender по вертикали, ширина продвижения по горизонтали). Растровые шрифты увеличиваются целым множителем.
- Панель предпросмотра: крупный глиф (ascender–descender = 60 % высоты окна предпросмотра), Show Metrics — пунктирные линии ascender, cap height, x-height, baseline, descender (подписи над линией, при нехватке места под ней, иначе на линии с подложкой) и сплошные вертикальные линии начала и конца продвижения с затуханием к краям. Cap height и x-height — из OS/2 (версия ≥ 2), иначе по высоте H и x.
- Имена и коды: имя Unicode (с заглавных букв), UTF-8 (U+XXXX), HTML (`&name;` или `&#N;`), NAME (имя глифа в шрифте), DEC.
- Поиск: символ, `U+XXXX`, `&#N;`, `&#xH;`, `&имя;`, десятичный код, имя глифа в шрифте, имя Unicode. Нет в шрифте — поле красноватое и плашка «Glyph not covered by font». Крестик очистки (Lucide x) — при наведении на поле с текстом.
- Клавиши: стрелки — выбор ячейки, PgUp/PgDn — на страницу, Home/End — первая/последняя.
- Ini: `[Glyphs]` H1, H2 (как в `[Info]`); `[Cache]` GlyphRanges, GlyphNotCovered, GlyphCellSize (16–128), GlyphMetrics — пишутся при закрытии, только изменённые.
- Инструменты разработчика: `cargo run --example glyph -- <файл> <символ> [px]` — глиф текстом в консоли.

Проверено: 37 тестов на Linux; `cargo check --release --locked` x86_64/i686 без предупреждений.
Не проверено: всё рисование вкладки Glyphs в TC; ввод в поле поиска внутри Lister (не перехватывает ли Lister буквы — например N/P).

**10.12 — версия 0.2.1 (номер — по слову владельца).**

Заголовки (small-caps / all-small-caps):
- Синтетические `small-caps` и `all-small-caps` в Info и Glyphs рисуют строчные буквы и цифры шрифтом 80 % от основного размера (было 75 %, цифры не уменьшались).

Вкладка Info:
- H3 (блок тега таблицы): радиус скругления углов увеличен до 4 px (`RoundRect` 8×8 при 100 % DPI); вертикальный отступ вокруг метрик Consolas уменьшен до 1 px (~4 px визуального отступа от края рамки до верха заглавных и от базовой линии до нижнего края); высота заголовка теперь считается от общей базовой линии `max(big_ascent, code_ascent + pad_v) + max(big_descent, code_descent + pad_v)`, поэтому нижняя граница блока больше не обрезается отсечением `IntersectClipRect`.
- Развёрнутый блок Font-specific в таблице `name`: вертикальная пунктирная линия перенесена на левый край колонки шеврона (`btn_x`), цвет — `pal.line` (как у остальных линий таблицы), фаза пунктира привязана к координатам документа.
- Таблица `Tables`: после `Tag` добавлена колонка `Name` с расшифровкой тега (`src/font/labels.rs::table_name`: таблицы OpenType, Apple AAT, Graphite и распространённые таблицы инструментов вроде `FFTM`, `TSI*`, `PfEd`, `TTFA`). В узком окне `split_grid` сжимает колонку `Name` с переносом строк.
- Раскладка таблиц плитками: подряд идущие узкие подсекции таблиц (заголовок H3 + таблица без длинных значений и кнопок сворачивания) размещаются плитками слева направо в свободном пространстве окна с зазором 24 px; таблицы с длинными значениями (> 40 знаков) или сворачиванием по-прежнему занимают всю ширину окна. Подсветка поиска F7, наведение и контекстное меню привязаны к горизонтальным границам плитки.

Проверено: 38 тестов на Linux; `cargo check --release --locked` x86_64/i686 без предупреждений; `dump` на DejaVu Sans (все 20 таблиц в `Tables` расшифрованы).
Не проверено: визуальная отрисовка в TC (H3 chip 4px radius / padding, пунктир у колонки шеврона, плитки таблиц, small-caps 80 % с цифрами).

**11.12 — версия 0.2.2 (номер — по слову владельца).**

Вкладка Info:
- Сворачиваемые многострочные поля (`Description`, `License` и др.): верхняя граница кнопки шеврона сдвинута вплотную к внутренней стороне верхней рамки (`b.y + 1` в `info_page::button_rect`), зазор в 2 px при наведении убран.
- Кликабельные строки таблицы `Tables`: строки, для которых в Tech Specs есть соответствующая подсекция H3 (например `name`, `head`, `hhea`, `maxp`, `OS/2`, `post`, `cmap`, `fvar`, `GSUB`, `GPOS`, `gasp`, `meta`, `DSIG`, `COLR`, `CPAL`), стали кликабельными (`info_page::table_target`). При наведении на такую строку показывается курсор-«палец» (`IDC_HAND`); при щелчке ЛКМ страница прокручивается к заголовку H3, а фон заголовка подсвечивается цветом `pal.found` и плавно затухает за ~1,2 с (300 мс удержание + 900 мс квадратичное затухание по таймеру `WM_TIMER`).
- Новый ключ `[Info] TablesLayout` (`FontLister.sample.ini`, `src/config.rs`, 2D-упаковщик `src/pack.rs`) с 4 режимами:
  - `default` (по умолчанию) — фиксированный логический порядок, узкие таблицы плитками в горизонтальных рядах;
  - `compact` — фиксированный логический порядок, подряд идущие узкие таблицы упаковываются в свободное место по алгоритму Skyline;
  - `dense` — сначала полноширинные таблицы, затем все узкие таблицы общим потоком с 2D-упаковкой Skyline;
  - `height` — сначала полноширинные таблицы, затем все узкие таблицы, отсортированные по высоте в горизонтальных рядах.

Проверено: 41 тест на Linux (включая `pack::tests` и `config::tests::sample_ini_parses`); `cargo check --release --locked` x86_64/i686 без предупреждений.
Не проверено: визуальная отрисовка и анимация в TC на Windows (убранный зазор кнопки шеврона, переходы по строкам `Tables` и затухание подсветки H3, все 4 режима `TablesLayout`).

**12.12 — версия 0.2.3 (номер — по слову владельца).**

Цветные шрифты (Color Emoji):
- Поддержка цветных глифов `COLR`/`CPAL` (v0 и v1), `CBDT`/`CBLC` (Noto Color Emoji) и `sbix` (Apple Color Emoji) работает через уже встроенный FreeType 2.13.2 (`FT_LOAD_COLOR` + `FT_PIXEL_MODE_BGRA`, без новых крейтов).
- Premultiplied BGRA рисуется в 32-битный DIB через `gdi::Canvas::blend_premul`; для `COLR`/`CPAL` выставляется цвет переднего плана текущей темы (`FT_Palette_Set_Foreground_Color`).
- Цветные растровые шрифты (`CBDT`/`CBLC`, `sbix`) выбирают ближайший strike и плавно масштабируются под запрошенный `px` (area-box при уменьшении, билинейно при увеличении) в `src/render.rs::scale_bgra`; высокие шрифты дополнительно вписываются в высоту ячейки.

Выбор вертикальных метрик (`resolve_metrics`, `src/render.rs`):
- Учтены расхождения `hhea` / `OS/2` / `head`: флаг `OS/2.fsSelection` `USE_TYPO_METRICS` (`0x0080`); случай `hhea.ascender < sCapHeight` (как в `Rockwell.ttc`: `1391 < 1507` → берётся `OS/2` `sTypoAscender=1548`, `sTypoDescender=-498`); положительный `descender` (инверсия знака); нулевой `hhea` (откат на `OS/2 Typo` → `OS/2 Win` → `head bbox`); неправдоподобные `sCapHeight`/`sxHeight` (`<= 0`, `> 2*upem` или `sxHeight > sCapHeight` → замер по `H`/`x`).

Вкладка Glyphs:
- Панель инструментов внизу: бегунок `Cell Size` перенесён налево и выровнен по левому краю таблиц глифов (`20 px`); переключатели `Unicode Ranges` и `Not covered` перенесены направо под панель предпросмотра.
- `Not covered`: области Private Use (`U+E000–F8FF`, `U+F0000–FFFFD`, `U+100000–10FFFD`) не разворачиваются пустыми непокрытыми ячейками (`unicode::is_private_use`).
- Правая панель предпросмотра: `Show Metrics` перенесён вверх над блоком глифа и выровнен по левому краю надписи `ascender`; блок предпросмотра сдвинут на 40 px вниз, нижняя граница — на 60 px ниже прежнего (плюс 20 px высоты); плашка под надписями метрик поверх пунктира теперь цвета фона панели (`pal.bar`); блок имён и кодов сдвинут на 20 px ниже верхней линии с увеличенным запасом снизу (`info_bottom = preview.bottom + 140 px`); базовые линии левых меток (`small_bold`) и правых значений (`ui`) в блоке кодов строго выровнены (`ui_asc - sm_asc`).
- Список диапазонов (TOC / оглавление) в нижней части правой панели: при включённом `Unicode Ranges` показывает все отображаемые диапазоны со своей полосой прокрутки (`toc_bar`) и колесом мыши; клик по пункту прокручивает таблицы глифов к его заголовку H2; при выключенном `Unicode Ranges` отображается притушенная неактивная рамка без пунктов.
- Поиск в Glyphs перенесён в стандартный диалог поиска Lister (Ctrl+F / F7 / F3 / Shift+F3), поле поиска с панели, плашка `GlyphNotCovered` и крестик очистки удалены (`docs/LICENSE-Lucide.txt` сохранён). Поддерживаются `LCS_MATCHCASE` (`Case sensitive`) и `LCS_WHOLEWORDS` (`Whole words only`) — точное совпадение значения поля при `Whole words only` и подстрочное при выключенном флаге (`render::glyph_matches`).

Проверено: 44 теста на Linux (включая `NotoColorEmoji.ttf` в цвете и масштабе, метрики `Rockwell.ttc`, `glyph_search_flags`, синхронизацию `langs/template.lng`); `cargo check --release --locked` x86_64/i686 без предупреждений; `glyph` example на `Rockwell.ttc` (`ascender=1548, descender=-498, cap_height=1507, x_height=1051`).
Не проверено: визуальная отрисовка в TC на Windows (Color Emoji в ячейках и предпросмотре, перестановка панели инструментов и правой панели, TOC со скроллом, поиск Lister на вкладке Glyphs).

**13.12 — версия 0.2.4 (номер — по слову владельца).**

Краш TC (0xC0000409 в FontLister.wlx на TTC 450 МБ, TOTALCMD.EXE — 32-битный):
- Причина (по отчёту, без воспроизведения): исключение 0xC0000409 — это `__fastfail`, которым Rust завершает процесс, когда не удалось выделить память (паника у нас ловится `catch_unwind`, а сбой выделения — нет). Плагин читал весь файл в один блок, а вкладка Glyphs делала вторую копию (`Rc::new(data.clone())`); при `ListLoadNext` новый файл читался, пока старый ещё в памяти. В 32-битном процессе после часа работы два-три непрерывных блока по 450 МБ не находятся — отсюда «то открывается, то падает».
- Исправлено:
  - TTC/OTC с диска больше не читается целиком: в памяти только каталоги таблиц (`font/ttc.rs`), выбранное начертание собирается из файла в отдельный sfnt по требованию (Info, Glyphs); имена начертаний для меню — только из таблиц `name`. Смещения в таблице `Tables` — файловые.
  - Данные шрифта общие для Info и Glyphs (`Rc`), без копии.
  - `ListLoadNext`: старый шрифт и его глифы освобождаются до чтения нового.
  - Чтение файла через `try_reserve`: нехватка памяти — сообщение «not enough memory to read N MB», а не падение TC.

Info:
- Details: `Language Support` → `Supported Languages`; при `meta` `slng` — полные английские названия (`en, ru` → `English, Russian`, `sr-Cyrl` → `Serbian (Cyrillic)`, `Latn` → `Latin`); при `meta` `dlng` — поле `Design Languages` между `Format` и `Supported Languages`. Названия — из реестра IANA (CC0), `data/langs.z` (66 КБ, `tools/gen_langs.py`, модуль `langs.rs`). Без `slng` — как раньше, кодовые страницы OS/2.
- `OpenType Features`: полные названия через запятую, по алфавиту.
- `Stylistic Sets`: номера вместо `ssNN`, подряд идущие без имён — через en dash (`1–4`), с именем — `1 Reference Mark, 2 Dotted Cross`. `Character Variants`: номера и диапазоны (`1, 3, 5–12`). Функция `features::number_list`.
- `TablesLayout=compact|dense|height`: свободное место справа заполняется («justify», `pack::justify`): таблицы одного ряда получают одинаковую прибавку ширины последней колонки и сдвигаются, последняя доходит до края или до соседней таблицы другого ряда (зазор 24 px сохраняется). Таблица `Tables` (в 1–4 частях) делит свободное место поровну между частями. `default` — без изменений.

Glyphs:
- Ctrl+колесо — Cell Size ±4; колесо над бегунком — ±1; на других вкладках Ctrl+колесо ничего не делает.
- `[Glyphs] ShowReserved=0|1` — с `Not covered` показывать неназначенные позиции блока (пустая ячейка с кодом); в предпросмотре пусто, направляющих нет, имя `<reserved>` (`<noncharacter>` для U+FDD0–FDEF и xxFFFE/xxFFFF), коды не выводятся (подписи остаются). Суррогаты не показываются.
- `[Glyphs] ShowControls=0|1` и `AlwaysShowControls=` (hex через запятую, диапазоны через `-`) — управляющие символы (Cc). Имя: `<control> Null`. Если шрифт символа не содержит, в ячейке и предпросмотре — бледный символ из блока Control Pictures (U+2400–2421, только C0 и DEL).
- Глиф 0 на плашке — `.notdef` вместо `#0`.
- H3 = число глифов на базовой линии H1 справа, 22 px от полосы прокрутки: `[Glyphs] H3`, `H3LightColor`, `H3DarkColor`, `H3Text=All Glyphs: %N` (пусто — H3 нет; без ключа — встроенный текст `AllGlyphs`). При выключенных `Unicode Ranges` общая таблица идёт сразу под H1 без H2. Длинное имя шрифта обрезается перед H3.
- Бегунок Cell Size: рельс короче на радиус кружка с каждой стороны, кружок не обрезается; надписи `Cell Size` (слева, 20 px) и число выступают за концы рельса.
- Подписи метрик: раскладка по вертикали без наложений (сверху вниз, потом снизу вверх в пределах блока); подложки рисуются до всех текстов — подложка больше не закрывает соседнюю надпись (`ArethusaPro-BoldItalic.otf`: cap height 85 / x-height 78).
- Оглавление: строка фильтра сверху (Lucide `funnel` слева, поле EDIT с подсказкой `Filter`, Lucide `x` справа, когда есть текст); нечёткий поиск по словам (`fuzzy.rs`: каждое слово запроса — подстрока или буквы по порядку; лучшие совпадения выше); Enter — к первому найденному диапазону, Esc — очистить (пустое поле — фокус обратно в окно). При выключенных `Unicode Ranges` — бледная надпись `Unicode Ranges is off`. Обрезанная строка — всплывающая подсказка с полным текстом (tooltip `TTF_TRACK`).
- Шрифты с таблицей `SVG `: `FT_LOAD_NO_SVG` — рисуется запасной контур glyf/CFF (без хуков SVG FreeType отдавал пустой глиф).

Поправка к 0.2.3: FreeType 2.13 сам рисует только COLR v0; COLR v1 он отдаёт графом заливок (`FT_Get_Color_Glyph_Paint`), картинки не делает. `Noto-COLRv1-noflags.ttf` (только COLR v1, контуры базовых глифов пустые) поэтому даёт пустые ячейки. Нужен свой рисовальщик (resvg/tiny-skia или painter skrifa) — вынесено на обсуждение вместе с OpenType-SVG.

Проверено: 51 тест на Linux (`font::ttc` на NotoSansCJK-Regular.ttc — каждое начертание совпадает с коллекцией; `meta` dlng/slng; `features::number_list`; `pack::justify`; `fuzzy`; `unicode::special`; `config` новые ключи и sample.ini); `cargo check --release --locked` x86_64/i686 без предупреждений; пик памяти при рисовании глифа из NotoSerifCJK-Regular.ttc (26 МБ) — 30 МБ.
Не проверено: всё рисование в TC на Windows (H3, бегунок, подписи метрик, фильтр оглавления, подсказка, ячейки control/reserved, Ctrl+колесо); ввод букв в поле фильтра внутри Lister; поведение на том самом TTC 450 МБ.

**13.12 — OpenType-SVG, COLR v1, EOT (версия пока 0.2.4: номер — по слову владельца).**

Цветные глифы (`src/color.rs`, resvg 0.51 без текста и растровых картинок):
- COLR v1: граф заливок читает сам read-fonts 0.47 (модуль `model`, отдельный skrifa не нужен) и переводит в SVG по образцу usvg (`src/text/colr.rs`, Apache-2.0 OR MIT): контуры, клипы, линейные и радиальные градиенты, режимы смешивания. Sweep-градиенты, которых нет в usvg, рисуются 180 клиньями по 2°, обрезанными контуром. Документ — в пространстве OpenType-SVG (единицы шрифта, y вниз, начало на базовой линии).
- OpenType-SVG: документ глифа из таблицы `SVG `; gzip распаковывается (miniz_oxide); область документа — em-квадрат (корню `<svg>` ставятся width/height = unitsPerEm: `viewBox="0 54.4 64 64"` в EmojiOne иначе давал крошечные глифы); общий документ на несколько глифов — рисуется только `id="glyphN"`; `var(--colorN, …)` и `currentColor` заменяются цветами CPAL и темы до разбора (usvg не читает `var()`); разобранные документы кэшируются и сбрасываются при смене темы.
- Защита: без внешних файлов и картинок (свои пустые resolvers), глубина вложенности 64, документ до 8 МБ, картинка глифа до 2048 px.
- В `render.rs` такие глифы идут в `color.rs`, остальное — FreeType, как раньше (COLR v0, CBDT, sbix, контуры). Ширина (advance) — от FreeType.
- Проверено картинками (`examples/sheet.rs`: строка символов в PNG): `Noto-COLRv1-noflags.ttf` (COLR v1) и EmojiOne Color (открытый шрифт Adobe, OpenType-SVG; в проект не входит) — цвета, градиенты, положение на базовой линии.

EOT (`src/font/eot.rs`, eot-parse 1.0.4, MPL-2.0):
- Распознаётся по заголовку (MagicNumber 0x504C на смещении 34, версия 0x00010000 / 0x00020001 / 0x00020002, EOTSize не больше файла) при любом расширении; в DETECT_STRING добавлены `EOT`, `FNTDATA` (шрифты из PowerPoint) и правило `[34]="L" & [35]="P" & [11]=0`.
- Распаковка: снятие XOR 0x50 и MicroType Express — eot-parse; паники декодера ловятся, выход данных за файл проверяется до вызова — повреждённый файл даёт ошибку, а не падение.
- Info: Format «…, in EOT (Embedded OpenType)» (с MTX — «, MicroType Express»), в Tech Specs таблица `EOT · Embedded OpenType header` (Version, Flags, Charset, Italic, Weight, fsType, имена, размеры).
- Проверено: тест на DejaVu Sans в EOT без сжатия и с XOR; настоящий EOT Lato от Google Fonts (версия 0x00020002) — Info и глифы. Не проверено: EOT со сжатием MicroType Express (нет образца файла).

Лицензии библиотек — `docs/NOTICE-libraries.txt` (входит в пакет; для MPL-2.0 указано, где взять исходники eot-parse).
Проверено: 58 тестов на Linux (без проверки на реальном COLR v1 — только с переменной `FONTLISTER_COLRV1`); `cargo check --release --locked` x86_64/i686 без предупреждений.
Не проверено: рисование в TC на Windows; прирост размера .wlx (на Linux не измерить: нужна сборка MSVC в Actions).

**13.12 — версия 0.2.5 (номер — по слову владельца).**

- Glyphs (Unicode Ranges включён): глифы без кода, которые COLR использует как фигуры цветных глифов (слои v0, PaintGlyph v1), вынесены из `Unencoded glyphs` в отдельную секцию `COLR components: N` (`color::colr_components`: обход графа каждого цветного глифа). В `Noto-COLRv1-noflags.ttf` это 18 679 глифов (#3448–#22126); последние 27 (#22127–#22153) COLR не использует — они остаются в `Unencoded glyphs`. При выключенных Unicode Ranges общая таблица не меняется.
- Запасной вариант: если цветной глиф (OpenType-SVG, COLR v1) не удалось нарисовать, рисуется его обычный контур через FreeType, без цвета.
- Info → Details: два соседних номера наборов и вариантов — через запятую (`1, 2`), диапазон — от трёх подряд (`4–6`); у Stylistic Sets имя после номера через средний точку: `1 · Reference Mark, 2 · Dotted Cross`.
- Glyphs: поля между H1 и первым H2 не складываются — берётся большее из H1Margin (низ) и H2Margin (верх).

Проверено: 58 тестов (`colr_components` на Noto-COLRv1-noflags.ttf, `number_list`); check x86_64/i686 --locked без предупреждений; Monomachus.ttf — строка Stylistic Sets с точками. Не проверено: рисование в TC; запасной контур (нет файла, на котором цветной глиф не рисуется).

**15.12 — версия 0.3.0 (номер — по слову владельца).**

Решения: база языков — Hyperglot; лицензия плагина не GPLv2-only (несовместима с Apache-2.0 данных); проверка шейпинга — обсуждается.

Coverage (`src/coverage.rs` — счёт, сортировка, фильтр; `src/coverage_page.rs` — рисование; `src/widgets.rs` — общие с Glyphs переключатели, иконки, полосы):
- Данные: `data/coverage.z` (95 КБ, 800 языков, `tools/gen_coverage.py`). YAML разбирает сама библиотека Hyperglot 0.8.2: наследование, обязательные знаки, группы «все письменности вместе» (сербский, японский).
- Счёт повторяет `Checker.get_supported_languages(shaping=False)`. Сверено с самим Hyperglot: DejaVu Sans, Noto Sans CJK, Noto Sans, Noto Sans Devanagari × 6 наборов настроек — списки языков одинаковы (`examples/coverage.rs`).
- Letters only: Base и обязательные знаки (как Hyperglot по умолчанию); выключен — ещё все Marks, Auxiliary, Punctuation, Numerals, Currency.
- Historical languages включает и исторические орфографии живых языков; Secondary orthographies — secondary, local, transliteration.
- Несколько орфографий языка в одной письменности: берётся лучше покрытая. Язык в двух письменностях в сводке считается один раз.
- Процент округляется, но 100 % — только полный охват, 0 % — только если нет ничего. Uncovered languages прячет языки с 0 %, числа Langs и сводка не меняются.
- Сортировка: Coverage ↓ / ↑ / выкл; вторая — имя или число, одна из них всегда включена. Общая для всех списков языков. Хранится в `[Cache]` вместе с переключателями.
- Фильтр ищет письменность, имя языка, самоназвание, код ISO; разбросанные буквы учитываются, только если точнее ничего нет. Enter при единственном найденном языке открывает его панель.
- `[Coverage] ShowVerified, ShowPreliminary, ShowDraft` (все 1).
- Клавиши: стрелки, PgUp/PgDn, Home/End — выделение; → раскрыть или открыть язык, ← свернуть или назад; Esc — из панели в список (перехват в keyhook, иначе Lister закроется). Esc в полях фильтра теперь тоже через keyhook. Ctrl+C копирует список текстом.
- Шрифт без карты Unicode (`Glyphs::unicode`): сообщение вместо списка.

Info:
- Details → PANOSE (`src/font/panose.rs`, названия по `DWRITE_PANOSE_*` из dwrite_1.h), новый вид поля `FieldKind::Tiles`: блоки по столбцам, не меньше трёх строк. Family Kind 0 и 1: строки #0 и #2 (Weight); прочие цифры больше 1 — как есть и предупреждение. Моноширинность сверяется с `post.isFixedPitch` в обе стороны: Proportion и Aspect = 9, Spacing = 3.

Цветные глифы (`src/color.rs`):
- Рисуется часть глифа в пределах 1,5 em по бокам, 2 em вверх, 1,5 em вниз; глиф любого размера виден. Несжатые SVG-документы без лимита, gzip — до 64 МБ или 100-кратного размера.

Двойной щелчок теперь приходит и на остальные вкладки как обычный второй щелчок (раньше терялся).

Проверено: 69 тестов; check x86_64/i686 --locked без предупреждений; страница Coverage отрисована программной заменой GDI (светлая и тёмная тема, 100 % и 150 %, узкое окно). Не проверено: в TC на Windows — всё рисование, ввод в фильтр, Esc, двойной щелчок, раскладка PANOSE.

**17.12 — версия 0.3.1 (номер — по слову владельца).**

Решение владельца: проверку шейпинга делать.

Coverage, счёт (`src/coverage.rs`, `src/shaping.rs`):
- Шейпинг: harfrust 0.16 (MIT, Rust-порт HarfBuzz) с признаками Hyperglot (`kern mark mkmk ccmp abvm blwm dist` вкл., `liga rlig rclt calt salt` выкл.). Проверки — как в Hyperglot 0.8.2 с порогом 0.01: соединение букв (арабская, нко, сирийская), посадка знаков в сочетаниях «буква + знак», конъюнкты и половинные формы деванагари. Язык покрыт, если есть все символы и шейпинг прошёл. Сверено с самим Hyperglot (`FontChecker`, shaping=True): DejaVu Sans, Noto Sans, Noto Serif, Noto Naskh Arabic, Noto Sans Devanagari, Fira Slav × Base/All — списки одинаковы.
- Особенность Hyperglot, которую повторяем: проверка знаков раскладывает и готовые буквы из трёх и более частей и переставляет знаки (`parse_chars`), поэтому у DejaVu Sans не проходят вьетнамский и новогреческий (ΐ ΰ, ấ ầ …), хотя готовые буквы в шрифте есть. Вопрос владельцу — в отчёте 17.12.
- Свои и общие символы: свойство Unicode Script (UAX #24, `fontTools.unicodedata.script` в генераторе). Свой — Script совпадает с письменностью орфографии (коды ISO 15924 из `script-names.yaml` Hyperglot; Georgian = Geor + Geok; японские Hiragana/Katakana/Kanji = Hira + Kana + Hani). Common, Inherited и буквы других письменностей — общие. Script_Extensions не берём: по нему U+02BC «свой» для бенгальской, вопреки примеру владельца. Генератор пишет в запись O два списка-исключения: общие в буквенных наборах и свои в Punctuation/Numerals/Currency.
- Полоса языка: синяя часть — свои символы, серая (slate grey) — общие. Полоса письменности — среднее полос её языков (каждый язык поровну); 0 % — только если ни у одного языка нет ни одного символа, малые доли округляются до 1 %. Число Langs — языки с полным охватом (с шейпингом).
- Unsupported scripts / languages: «неподдержанный» — без единого своего символа (общие вроде цифр и апострофа не в счёт). Выключенный переключатель прячет такие строки.
- Character sets: Base = Hyperglot по умолчанию (Base и знаки, без которых нельзя набрать буквы), All = ещё Marks, Auxiliary, Punctuation, Numerals, Currency. Auxiliary в Base не добавлен — вопрос владельцу.
- Данные `data/coverage.z` 95 → 144 КБ: авторы и источники языков, свои/общие символы, строки для проверок шейпинга.

Coverage, вид (`src/coverage_page.rs`, `src/widgets.rs`, `src/icons.rs`):
- Сверху вниз: имя шрифта и кнопки Hyperglot | Unicode (Unicode — пока текст-пояснение), линия, сводка (Language Data / Covered by font / Database и флажки Include в две колонки; в узком окне флажки уходят под первую колонку), список, строка фильтра во всю ширину (воронка по левому краю шевронов), панель инструментов (Unsupported scripts, Unsupported languages, Character sets: Base | All).
- Флажки Verified / Preliminary / Draft пишут те же ключи `[Coverage] ShowVerified/ShowPreliminary/ShowDraft`. Новые ключи `[Cache]`: CoverageUnsupportedScripts, CoverageUnsupportedLangs, CoverageAllSets, CoverageSource (CoverageUncovered и CoverageLettersOnly больше не читаются).
- Значки Ⓥ Ⓟ Ⓓ крупнее (шрифт ×1,25 от интерфейсного, высота строки та же). Знак шейпинга — свой рисунок (квадрат с буквой S, не символ шрифта): серый — прошёл, цвет предупреждения — не прошёл, контур — не проверялся (нет символов или шрифт не OpenType). Подсказки на значках и полосах.
- Кнопка открытия языка — Lucide panel-top.
- Панель языка — «окно» поверх сводки, списка и фильтра: рамка, лёгкая тень, имя и крестик (Esc и ← тоже закрывают), сводка в три колонки (Contributors из YAML), Coverage / In Sets / Shaping, двухцветная полоса, наборы с ячейками (символ 38×40 как раньше, под ним плашка с кодом без U+), Design requirements, Note, Sources (из YAML, без звёздочек Markdown). Раздел Missing characters убран.

Info (`src/font/checks.rs`, `src/info_page.rs`, `src/viewer.rs`):
- Раздел Checks между Details и Tech Specs, 10 проверок своим кодом по fontspector: .notdef (mandatory_glyphs), обрезка по usWinAscent/usWinDescent (family/win_ascent_and_descent, по head yMax/yMin), межстрочные метрики OS/2 = hhea (os2_metrics_match_hhea, не для CJK), моноширинность по ширинам глифов против post.isFixedPitch и PANOSE (opentype/monospace), PANOSE (лишние цифры для Family Kind — перенесено из Details), высоты sxHeight/sCapHeight против x и H (своя проверка, допуск 1 % em), пробел и неразрывный пробел (whitespace_widths), unitsPerEm (opentype/unitsperem), xAvgCharWidth (opentype/xavgcharwidth, предупреждение от 11 единиц), hhea.advanceWidthMax (opentype/maxadvancewidth). Нет предупреждений — зелёная галочка Lucide circle-check и «No problems found: all N checks passed.»; предупреждения — Lucide triangle-alert.
- Нижняя панель с переключателями Checks и Tech Spec: прячет и показывает разделы (`SecKind`), ключи `[Cache] InfoChecks`, `InfoTechSpecs`. Copy All копирует только видимые разделы.
- `sfnt::info` получает байты шрифта и номер грани — для контуров (read-fonts model).

Проверено: 75 тестов (шейпинг против Hyperglot на DejaVu Sans, свои/общие символы, полоса письменности, проверки Info на DejaVu Sans, DejaVu Sans Mono, Noto Naskh); check x86_64/i686 --locked без предупреждений; вкладка Coverage отрисована программной заменой GDI (светлая/тёмная, 100 %/150 %, узкое окно, панель языка, Unicode). Не проверено: в TC на Windows всё рисование; вкладку Info с Checks и панелью на Linux не отрисовать (только текстом через `examples/dump.rs`); размер .wlx с harfrust (по замеру 15.12 около +1 МБ).

**18.12 — версия 0.3.2 (номер — по слову владельца).**

Решения владельца по вопросам 0.3.1: Auxiliary в Base не добавлять (как Hyperglot по умолчанию); «неподдержанная» письменность/язык — без единого своего символа (как сделано); в проверке диакритики отойти от Hyperglot (ниже).

*Отступление от Hyperglot (пометка владельца — со временем, возможно, вернуться).* Проверка посадки знаков (`check_mark_attachment`) в Hyperglot 0.8.2 раскладывает и готовые буквы из трёх и более частей и при этом переставляет знаки (`parse_chars`): ΐ шейпится как ι + ́ + ̈, ấ — как a + ́ + ̂. Шрифт с готовыми буквами без GPOS для такой перестановки проверку не проходит, хотя буквы рисует правильно (DejaVu Sans: вьетнамский, новогреческий; Elzevir Nova: новогреческий — из-за этого в 0.3.1 его сводка показывала 0 языков при 100 % у Modern Greek). Теперь буква, которая есть в шрифте одним символом, проверку проходит (`coverage::attached`; генератор пишет в запись кластера саму букву). Числа расходятся с Hyperglot: DejaVu Sans Base 664 → 667 (ell, soy, vie), All 618 → 623; Inter и Elzevir Nova +1 (ell); Noto Sans, Noto Sans Devanagari, Noto Naskh Arabic, Fira Slav — без изменений. Сравнение — `examples/coverage.rs` против `FontChecker(...).get_supported_languages(shaping=True)`.

Coverage:
- Сводка: если есть языки со всеми символами, но не прошедшие шейпинг, после «Covered by font» оранжевым: «N more with every character fail shaping (S sign)» (`Report::failed_shaping`). Такие языки не покрыты (как в Hyperglot), а их полоса символов — 100 %.
- Активная кнопка Hyperglot | Unicode синяя, как у Base | All.
- Серая часть полос — Cadet Grey #91A3B0 (вместо Slate Grey). Ключи `[Coverage] BaseSetLightColor, BaseSetDarkColor` (часть полосы со своими символами письменности, по умолчанию синий темы) и `AllSetsLightColor, AllSetsDarkColor` (общие символы, Cadet Grey); формат #RRGGBB.
- Подсказки: кнопка языка — «Open Language Panel»; подсказки полос — в несколько строк по смыслу.
- Панель языка: рамка — серая линия 1 px по самому краю (тень начиналась через пиксель — получался белый зазор); анимация открытия (проявление и подъём на 16 px, 180 мс) и закрытия (угасание, 140 мс), кадры по таймеру 15 мс; если в Windows выключена анимация (SPI_GETCLIENTAREAANIMATION), панель открывается сразу. Под проявляющейся панелью видна сводка и список, они гаснут вместе.
- Заголовки наборов без «· not counted …» (наборы в учёте названы в In Sets).
- Sources — список с маркерами и висячим отступом; веб-адреса в Sources, Note и требованиях — ссылки (цвет, подчёркивание, рука, подсказка с адресом, щелчок открывает браузер). Свой перенос строк по словам, длинный адрес переносится по буквам.

Info:
- Variable-шрифты: именованные экземпляры `fvar` — отдельные пункты меню Faces, как грани TTC (`FontFile::slots`, `Instance`); открывается экземпляр со значениями осей по умолчанию. Глифы рисует FreeType для выбранного экземпляра (номер экземпляра в битах 16+ индекса грани); цветные глифы, шейпинг Coverage и Checks — по умолчанию. В General: Style и Postscript name экземпляра, новое поле Axis Values («opsz 14, wght 100»). Имена — из таблицы name как есть (Inter: SemiBold, ExtraBold; fontview показывает Semibold, Extrabold — Windows их нормализует).
- Details → Technologies: то, что fontview.exe пишет под именем шрифта. В шрифте это не хранится и Microsoft правило не описывает; выведено по наличию таблиц и совпало с fontview на InterVariable.ttf и ElzevirNova.otf: OpenType Layout (GSUB, GPOS, GDEF, BASE или JSTF), Digitally Signed (DSIG), TrueType Outlines (glyf) или PostScript Outlines (CFF, CFF2), OpenType Font Variations (fvar).
- Details: OpenType Features — колонками (не меньше 2 строк в колонке), Stylistic Sets и Character Variants с именами — колонками «1. Имя» (не меньше 3 строк; без имён — по-прежнему «1, 2, 5–8»). Имена cvXX (FeatUILabelNameID) теперь читаются. По спецификации параметры (FeatureParams) есть только у 'size', 'ssXX', 'cvXX': добавлено поле Optical Size из 'size' (размер, диапазон, имя диапазона). Колонки — общий вид поля `FieldKind::Columns(n)` с PANOSE (`Tiles`, 3 строки).
- Checks выровнен по колонке значений разделов выше (одна ширина подписей у всех разделов, кроме Tech Specs).
- Переключатель «Tech Specs» (была потеряна буква).

Проверено: 76 тестов (экземпляры UbuntuMono[wght]: имена, значения осей, FreeType рисует их по-разному; шейпинг с новым правилом; Technologies на DejaVu Sans); check x86_64/i686 --locked; Coverage на программной замене GDI (Elzevir Nova: 1 язык, панель Modern Greek; источники со ссылками; кадр анимации). Не проверено: в TC на Windows — анимация, ссылки, подсказки, вкладка Info (колонки, Checks, Faces с экземплярами); вкладку Info на Linux можно смотреть только текстом.

**18.12 (вечер) — доделки 0.3.2 (номер версии не менялся: нового номера владелец не назвал).**

- Info → Details: у колонок с номерами (Character Variants, Stylistic Sets) ширина номера считается для каждой колонки отдельно: колонка «1.» … «9.» начинается по краю значений, а не с отступом под «14.» из соседней колонки (`Kind::Tiles { blocks: (x, cols) }`).
- Coverage → сводка: цифры и подписи стоят на одной базовой линии — каждый шрифт ставится по своему ascent (`gdi::ascent`); раньше по низу строки, и крупные цифры поднимались.
- Coverage → сводка: вместо оранжевой надписи после «Covered by font» — значок предупреждения (Lucide triangle-alert), пояснение во всплывающей подсказке. Значок помещается в промежуток до колонки Include, колонки не сдвигаются.

**19.12 — версия 0.4.0 (номер — по слову владельца): вкладка Specimen по схеме владельца.**

- `src/specimen.rs` (без Windows, с тестами): чтение `config\charmap.cfg`, `pangrams.cfg`, `custom.cfg` (UTF-8, BOM допускается; строки файла с 1, пустые строки в конце не считаются; нет файла — встроенный текст, нет custom.cfg — раздела нет), ключи `[Specimen] CharMap`, `Pangrams` (номера строк через запятую; первые 3 строки Character Map и 1 строка Pangrams всегда есть), перенос текста по словам до ширины (слово шейпится вместе с пробелами после него; слово шире строки рвётся между кластерами; абзац справа налево — слова справа, строка у правого края).
- `src/specimen_page.rs`: H1 (имя шрифта), SH (Version · число глифов), разделы H2 Character Map, Pangrams, Custom Text; кнопки строк (Lucide chevron-down — меню из строк файла, trash-2 — удалить, plus — добавить строку: первую строку файла, которой ещё нет); панель: бегунки Specimen size, Custom Text size (8–144 pt, по умолчанию 32 и 16, `[Cache] SpecimenSize`, `CustomTextSize`), opsz и wght — только если они есть у шрифта.
- Текст шейпит harfrust (признаки по умолчанию: кернинг, лигатуры), при значениях осей — экземпляр read-fonts (`FontShaper::shape_text`); глифы рисует FreeType при тех же значениях (`Glyphs::set_variations`, `FT_Set_Var_Design_Coordinates`). У вкладки свой экземпляр Glyphs: бегунки не меняют вкладку Glyphs. Выбор начертания в Faces задаёт значения осей заново. Шрифты не OpenType (Type 1, FON): глиф на символ, ширины FreeType.
- Символа нет в шрифте — пустая рамка (контур) серого цвета интерфейса высотой с прописную и шириной 0,6 em. Предложено вместо .notdef из Segoe UI: не зависит от системных шрифтов, сразу видно, что это не глиф шрифта.
- Колесо: Ctrl+колесо и Ctrl+плюс/минус/0 — размер текста под мышью (Custom Text или остальные разделы, шаг 2 pt, 0 — по умолчанию); колесо над бегунком — его значение (размер — 1 pt, wght — 1, opsz — 0,1).
- `[Specimen]`: H1, H1Margin, H1LightColor, H1DarkColor; SH, SHLightColor, SHDarkColor; H2, H2Margin, H2LightColor, H2DarkColor, H2LightBackColor, H2DarkBackColor (полоса во всю ширину, по умолчанию нет), H2Border (по умолчанию 1); CharMap, Pangrams. Капители H2 синтезируются шрифтом 80 %.
- Файлы `config/*.cfg` в репозитории попадают в пакет (release.yml копирует папку config без README).

Проверено: 78 тестов (файлы, ключи, перенос строк, справа налево); check x86_64/i686; программная отрисовка вкладки (Inter: opsz/wght, wght 900; DejaVu Sans тёмная; Elzevir Nova — рамки вместо кириллицы; Noto Naskh Arabic — арабский справа налево). Не проверено: в TC на Windows — меню строк, перетаскивание бегунков, Ctrl+колесо и Ctrl+плюс/минус/0 (их может перехватывать сам Lister).

**21.12 — версия 0.5.0 (номер — по слову владельца): вкладка Tester, доработки Specimen, Glyphs, Info.**

Сборка и настройки:
- release.yml и prerelease.yml всегда копируют папку `config` (все файлы, кроме README) и прерывают сборку, если в пакете нет charmap.cfg, pangrams.cfg, custom.cfg или tester.cfg. Раньше копирование шло только при условии `Get-ChildItem config -File -Exclude README.md`.
- FontLister.sample.ini: секции в порядке вкладок — [Specimen], [Coverage], [Glyphs], [Info], [Tester], затем [Preferences] (вкладка Settings) и [Cache]. Описание ключей Hn перенесено в [Specimen] (первую секцию), остальные ссылаются на неё.

Файлы .cfg:
- Во всех .cfg строка, которая начинается с `;`, — комментарий (`specimen::cfg_lines`). Номера строк в `[Specimen] CharMap` и `Pangrams` считаются без комментариев.
- custom.cfg и tester.cfg: строка `;#` — заголовок; текст — от заголовка до следующего или до конца файла, без комментариев и без пустых строк по краям (`specimen::cfg_texts`). Строки до первого заголовка — текст без заголовка. Встроенные тексты (если файла нет) — те же файлы из `config` (`include_str!`).

Specimen:
- Specimen size по умолчанию 20 pt.
- `[Specimen] NotDef`: `font` (по умолчанию) — глиф .notdef шрифта, если в нём есть рисунок (`notdef_drawn`: глиф 0 при 64 px не пустой), иначе рамка; `box` — всегда рамка. Действует и на Tester. Ширина символа при `font` — ширина .notdef шрифта, при рамке — не меньше 0,6 em.
- Custom Text: шеврон меню, как у строк других разделов; пункты — заголовки custom.cfg без `;#` и без номеров; выбор — `[Specimen] Custom` (номер заголовка с 1). Нет заголовков — нет шеврона, текст во всю ширину.
- Бегунок Custom Text size: крайнее левое положение — Off (раздел скрыт, `[Cache] CustomTextSize=0`), первый шаг вправо — 8 pt.
- Бегунки осей: `VA: Optical size` и `VA: Weight`, подсказки `Variable Axis: Optical size`, `Variable Axis: Weight`. Ширина бегунков: вместе во всю панель, каждый не шире 600 px.
- Клавиши Вверх, Вниз, PgUp, PgDn, Home, End прокручивают Specimen и Tester (раньше — только Info).

Info: `Units per eM`.

Glyphs: надпись `N UPM` (unitsPerEm) в правом верхнем углу блока предпросмотра — на базовой линии подписи переключателя Show Metrics, правый край по правому краю чисел метрик, шрифт и цвет чисел метрик; скрыта при выключенном Show Metrics и у растровых шрифтов.

Tester (`src/tester_page.rs`; перенос строк, выключка, отступ — `specimen::layout` и `specimen::place`, с тестами):
- Текст: заголовок tester.cfg (`[Tester] Text`), каждая строка — абзац. Шейпинг harfrust по словам; слова кэшируются в единицах шрифта, поэтому размер, интерлиньяж, отступы и выключка не шейпят текст заново.
- Выключка: влево, по центру, вправо, по ширине (растягиваются пробелы внутри строки; последняя строка абзаца — к началу строки). Пробелы на краях строки места не занимают. Абзац справа налево: отступ первой строки справа.
- Бегунки (иконки Lucide слева, название и единица — в подсказке): Size 8–144 pt (18), Leading 80–300 % размера (140, шаг 5), Tracking −200…+800 тысячных em (0, шаг 10; добавляется к каждому глифу с шириной), First Line Indent 0–5 em (0), Space After 0–3 em (0,5). Интерлиньяж: половина лишнего места над строкой, как в CSS.
- Кнопка текста: заголовок и шеврон; меню текстов открывается над кнопкой. Кнопка панели — Lucide panel-right-open / panel-right-close.
- Панель OpenType Features справа (300 px, не больше 45 % окна): переключатель для каждой фичи GSUB/GPOS — тег и имя (у ssXX/cvXX — имя из шрифта, в подсказке — всё). Начальное положение — как у HarfBuzz по умолчанию (`shaping::ON_BY_DEFAULT`: kern, liga, calt, ccmp, locl, mark, формы арабского и индийских письменностей …); в шейпер уходят только фичи, положение которых отличается от умолчания (`feature_values`). У variable-шрифта сверху «Variable Axes» — бегунок для каждой оси. Положения переключателей и осей не сохраняются: новый шрифт или начертание — снова по умолчанию. Панель прокручивается колесом, справа тонкая полоса положения.
- Колесо: Ctrl+колесо и Ctrl+плюс/минус/0 — размер текста; над бегунком — его значение; над панелью — прокрутка панели.
- `[Cache]`: TesterAlign (left | center | right | justify), TesterSize, TesterLeading, TesterTracking, TesterIndent, TesterSpaceAfter (em, одна цифра после точки), TesterFeatures (панель открыта, 1).
- Иконки Lucide (новые): text-align-start, -center, -end, -justify; a-large-small (Size), list-chevrons-up-down (Leading), move-horizontal (Tracking), list-indent-increase (First Line Indent), between-horizontal-end (Space After), panel-right-open, panel-right-close.

Проверено: 81 тест (комментарии и заголовки .cfg, встроенные custom.cfg и tester.cfg, выключка, отступ, справа налево, ключи [Tester] и [Cache], фичи по умолчанию); check x86_64/i686 --locked без предупреждений; программная отрисовка Tester (Inter: панель с осями и cv-именами, по центру, трекинг; DejaVu Serif: политоника, по ширине, отступ 2 em; Elzevir Nova: .notdef шрифта) и Specimen (меню Custom Text, Off, VA-подписи и подсказки, ширина бегунков, NotDef=box); шейпинг с cv11 и без calt на Inter. Не проверено: в TC на Windows — всё новое; надпись `N UPM` (вкладку Glyphs программной отрисовкой не смотрел, расчёт базовой линии — как у сводки Coverage).

**22.12 — версия 0.5.1 (номер — по слову владельца).**

Ответы владельца по 0.5.0: фичи Tester включены сначала как у HarfBuzz; настройки Tester — в [Cache]; прокрутка клавишами Specimen и Tester остаётся; положения переключателей фич и осей не сохраняются.

- config: новые charmap.cfg (добавлен греческий) и pangrams.cfg (много панграмм, лишние закомментированы `;`) — только файлы; встроенные в код тексты (если файла нет) прежние: три панграммы и пять строк Character Map.
- Specimen: заводские значения бегунков — `[Specimen] SpecimenSize` (20), `CustomTextSize` (16; 0 = Off). С них плагин начинает, пока в [Cache] нет своих; к ним ведут Ctrl+0 и Alt+щелчок по бегунку. Alt+щелчок по бегунку оси — значение, с которым открылось начертание (экземпляр из Faces или умолчание оси). Подсказки осей: `Variable Axes: Optical size (opsz)`, `Variable Axes: Weight (wght)` — одни строки на Specimen и Tester (в задании для Tester было «Variable axes» со строчной: взято одно написание).
- Glyphs: Show Metrics срабатывает только на переключателе и его надписи (ширина — `widgets::switch_width`, запоминается при отрисовке), не на пустом месте справа и не на `N UPM`.
- Tester: панель инструментов в два ряда. Слева — кнопка текста над кнопками выключки; справа — кнопка панели OpenType Features над кнопкой сброса (Lucide list-restart). Бегунки делят место между ними поровну в своём ряду, без предела ширины: без осей сверху Size, Leading, снизу Tracking, First Line Indent, Space After; у variable-шрифта сверху Size, Leading, Tracking, снизу First Line Indent, Space After, Optical size, Weight (только opsz и wght, как на Specimen; другие оси на Tester больше не показываются). Блок осей из панели OpenType Features убран.
- Tester: иконки Leading — line-height, Tracking — letter-spacing, Optical size — chevrons-left-right-ellipsis, Weight — weight-tilde. Шаг Leading и Tracking — 1 (колесо и перетаскивание).
- Tester: заводские значения — `[Tester] Align, Size, Leading, Tracking, Indent, SpaceAfter` (`TesterLook` в `TesterSettings::default`); текущие — по-прежнему `[Cache] Tester…`. Alt+щелчок по бегунку — его заводское значение; кнопка сброса — выключка и все бегунки по [Tester], оси — как при открытии начертания, фичи — как у HarfBuzz по умолчанию. Ctrl+0 — заводской размер.
- Панель глифа в кривых (двойной щелчок по глифу): по заданию сначала выбор библиотек; предложено — FreeType (точки контура, уже в плагине) + tiny-skia (рисование, уже в плагине через resvg) + kurbo (геометрия кривых, тоже уже в плагине). Ждём решения владельца.

Проверено: 81 тест (новые ключи [Specimen] и [Tester]); check x86_64/i686 без предупреждений; программная отрисовка Tester (два ряда с осями и без, Alt+щелчок по Leading, колесо по Tracking — шаг 1) и Specimen (Alt+щелчок по размеру, подсказка оси). Не проверено: в TC на Windows; Show Metrics глазами; не перехватывает ли Alt+щелчок сам Lister/TC (меню окна по Alt).

**22.12 (вечер) — версия 0.6.0 (номер — по слову владельца): панель глифа в кривых, Typetester, бегунки VF-шрифтов.**

Решения владельца по 0.5.1: одно написание «Variable Axes» для обеих вкладок; Alt+щелчок заменить на Ctrl+щелчок (Alt мог открывать меню окна); для панели в кривых — FreeType + tiny-skia + kurbo; размеры — все предложенные и UPM; номера точек и координаты не нужны, нужна заливка под контуром, пробел держат — сплошная; сдвиг не нужен, нужен масштаб принятыми сочетаниями.

- Вкладка Tester переименована в Typetester: файл `config\typetester.cfg`, секция `[Typetester]`, ключи `[Cache] Typetester…`, значение `Tab=typetester` (старое `tester` тоже понимается), модуль `typetester_page.rs`. README.md не трогали (там «Tester» в списке вкладок) — правится только по слову владельца.
- Новый `config\custom.cfg` от владельца (добавлен текст «Панграмма Александра Колесникова»).
- Сброс бегунка к заводскому значению: Ctrl+щелчок (вместо Alt+щелчка) на Specimen и Typetester.
- Бегунки осей (Specimen и Typetester): теперь все оси шрифта, не только opsz и wght. Подпись `VA: …` — имя оси, зарегистрированной в OpenType (Weight, Width, Optical size, Slant, Italic), иначе тег (YTUC). Подсказка `Variable Axes: имя (тег)`: имя зарегистрированной оси, иначе имя оси в самом шрифте (fvar axisNameID, `sfnt::axis_names`; Roboto Flex: «Parametric Uppercase Height»), иначе только тег. На Typetester у бегунков осей подписи вместо иконок; иконки chevrons-left-right-ellipsis и weight-tilde убраны.
- Раскладка бегунков (`specimen::slider_rows`, с тестами): ширина 100–600 px. Specimen — один ряд, Typetester — 2 + 3, с одной осью 3 + 3, с двумя 3 + 4; если ряд при ширине 100 px не помещается или осей больше двух — столько рядов, сколько нужно, поровну, длинные ряды сверху. Больше двух рядов — кнопка сворачивания до двух (Lucide square-chevron-down / square-chevron-up) в правом нижнем углу панели (под мышью остаётся на месте). Новый шрифт или начертание — панель развёрнута.
- Typetester: слева кнопка текстов, под ней кнопка сброса по её левому краю и кнопки выключки по её правому краю; справа кнопка панели OpenType Features (сверху) и кнопка сворачивания (внизу, когда нужна). Подсказка кнопки сброса — «Reset to Defaults»; под мышью её иконка красная (`Palette::danger`: #C42B1C светлая тема, #FF99A4 тёмная).
- Leading: шаг 1 % был, но высота строки округлялась до целых пикселей (1 % от 18 pt — 0,24 px), поэтому текст сдвигался раз в несколько процентов. Теперь высота строки и отступ после абзаца считаются дробно, округляется только положение базовой линии каждой строки: каждый процент сдвигает нижние строки (на 78 строках — на 19 px).
- Панель глифа в кривых (`outline.rs` — без Windows, с тестами; `outline_panel.rs`): двойной щелчок по глифу таблицы или Enter; Esc и крестик закрывают; анимация, тень, рамка и строка заголовка — как у панели языка Coverage. Рамка: от панели вкладок до панели инструментов (отступы 6 и 4 px, как у панели Coverage, чтобы была видна тень), по 20 px от краёв окна. Заголовок — имя Unicode, иначе U+XXXX; у глифа без кода — его имя в шрифте, иначе #номер.
  - Точки контура — FreeType (FT_LOAD_NO_SCALE: единицы шрифта, при выбранных значениях осей), как они записаны в шрифте; кривые и точные габариты — kurbo; рисует tiny-skia в часть DIB (копия в RGBA и обратно).
  - Показано: метрические линии (ascender, cap height, x-height, baseline, descender) с подписями слева; линии x = 0 и ширины глифа; габаритная рамка пунктиром; заливка (цвет акцента темы, полупрозрачная); контур; узлы на кривой — квадрат (угол) или круг (гладкий), управляющие точки — маленькие круги, рычаги — линии; первая точка контура — цветом акцента. Размеры: LSB, ширина габарита, RSB, ниже — advance; справа — высота габарита; вверху справа — UPM. Подписи LSB и RSB, если не помещаются на отрезке, — снаружи.
  - Пробел держат — глиф залит цветом текста (чёрный в светлой теме, светлый в тёмной: чёрный на тёмном фоне не виден), без узлов и контура. Отпускание клавиши ловит хук клавиатуры (`keyhook`: теперь и отпускание, `viewer::hook_key_up`).
  - Масштаб: Ctrl+колесо (вокруг точки под мышью), Ctrl+плюс/минус (вокруг середины), Ctrl+0 — весь глиф; 0,25–64 раза. По умолчанию вписаны и глиф, и метрики (глиф выше ascender или ниже descender виден целиком). Влево/вправо — предыдущий/следующий глиф таблицы (масштаб сбрасывается).
  - kurbo 0.13 и tiny-skia 0.12 уже были в сборке через resvg/usvg: в Cargo.lock добавились только связи.

Проверено: 84 теста (раскладка бегунков, подписи осей, кривые TrueType/CFF и габариты, рисование); check x86_64/i686 без предупреждений; программная отрисовка: Typetester и Specimen с Roboto Flex (13 осей: 3 ряда и свёрнуто в 2), без осей и с двумя; панель в кривых — Inter «g», «f» с масштабом, DejaVu Serif «Å» (светлая и тёмная), Elzevir Nova «Ω» залитая. Не проверено: в TC на Windows — двойной щелчок, Enter, Esc, пробел (не отдаёт ли Lister пробел раньше хука), Ctrl+щелчок, анимация панели.

**22.12 (ночь) — версия 0.6.1 (номер — по слову владельца): доработки панели глифа в кривых.**

Проверка владельца 0.6.0: заливка пробелом не перехватывается Lister; Ctrl+колесо меняет масштаб панели, не трогая вкладку.

- Неполадка: полоса прокрутки таблицы, полоса прокрутки списка Unicode Ranges и поле фильтра — отдельные окна Windows, они рисовались поверх панели. Пока панель открыта (и пока идёт анимация закрытия), они скрыты (`Viewer::outline_covers`); после закрытия возвращаются.
- Нижний край панели — на верхней линии панели инструментов вкладки (зазора больше нет).
- `Units Per eM: N` вместо `N UPM`, на 2 пункта крупнее мелкого текста интерфейса, отступы 20 px справа и 14 px сверху. В правом нижнем углу — `Zoom: N%` тем же кеглем: пикселей на единицу шрифта × 100 (100 % — единица шрифта равна пикселю; так масштаб считают редакторы шрифтов). Подписи метрик и размеров — на 1 пункт крупнее.
- Масштаб при открытии — треть от вписанного в панель (Ctrl+0 возвращает его же); пределы — от 0,05 до 64 вписанного.
- Боковые пунктиры габарита продолжены: вверх на 28 px с затуханием, вниз до размерной линии LSB/RSB и ниже на 28 px с затуханием.
- Сдвиг: пробел и левая кнопка мыши; курсор — рука (Lucide hand), при перетаскивании — сжатая рука (hand-grab); курсоры собираются из иконок (чёрный контур на белой кайме, размер системного курсора). Отпустили пробел — сдвиг кончается.

Проверено: 84 теста; check x86_64/i686 без предупреждений; программная отрисовка панели (Inter «g» при открытии, DejaVu Serif «f» в тёмной теме с масштабом). Не проверено: в TC на Windows — скрытие полос и поля фильтра, сдвиг, курсоры.

**22.12 (поздняя ночь) — версия 0.6.2 (номер — по слову владельца).**

Проверка владельца 0.6.1: скрытие полос и фильтра, нижний край панели, `Units Per eM: N`, подписи метрик — в порядке.

Панель глифа в кривых:
- Масштаб при открытии на 15 % больше (треть вписанного × 1,15).
- Верх и низ габарита продолжены пунктиром, как бока: влево с затуханием; вправо до размерной линии высоты box, дальше с затуханием.
- На концах размерных линий остались только диагональные засечки: короткие выносные отрезки убраны (их место заняли пунктиры габарита и линии отступов).
- Рычаги: линия только от узла на кривой к соседней управляющей точке; две управляющие точки подряд не соединяются (у TrueType между ними подразумеваемый узел, линия между ними тоже убрана). Управляющие точки — закрашенные кружки цвета акцента со слабым ободком (размытый край).
- Курсор-рука: ладонь закрашена белым (заливка изнутри замкнутого контура), белая кайма 1,5 px, рисуется в 4 раза крупнее и уменьшается (ровные края в обеих темах); иконка — 5/8 размера системного курсора, раньше 3/4 (`icons::cursor_image`, с тестом).

Панели инструментов Specimen и Typetester:
- Кнопка сворачивания: Lucide chevrons-down, когда свёрнуто (развернуть), chevrons-up, когда развёрнуто (свернуть); подсказки `Expand Toolbar` / `Collapse Toolbar` (в задании «Tollbar» — опечатка, исправлено).
- Typetester: ряды ниже второго занимают и место под кнопками слева (а кроме последнего ряда — и справа): дыры под выключкой нет.

Проверено: 84 теста; check x86_64/i686 без предупреждений; программная отрисовка: панель в кривых (Inter «o» крупно, «g» при открытии), курсоры в светлой и тёмной теме (увеличено), Typetester с Roboto Flex (3 ряда). Не проверено: в TC на Windows.

**23.12 — версия 0.6.3 (номер — по слову владельца).**

Проверка владельца 0.6.2: пересечение вертикальных пунктиров — хорошо; лапка лучше, но с ореолом в светлой теме.

Панель глифа в кривых:
- Масштаб при открытии ещё на 30 % больше (треть вписанного × 1,15 × 1,3).
- Верхний край панели — на нижней линии панели вкладок (зазора нет); тень и анимация не рисуют поверх панели вкладок.
- Переключатель `Show nodes` в левом нижнем углу: узлы и рычаги; по умолчанию включён, `[Cache] GlyphNodes`.
- Заливка глифа теперь непрозрачная, цвет — `[Glyphs] OutlineFillLightColor` (#C7DEF1) и `OutlineFillDarkColor` (#30596F): это прежний полупрозрачный цвет акцента (22 % над белым, 35 % над #202020), сведённый в один. Чтобы направляющие оставались видны сквозь глиф, заливка рисуется первой, направляющие — поверх; сплошная заливка (пробел) — поверх направляющих.
- Контур узлов: был 1,25 px, теперь 0,75 px. Размер узлов и точек рычагов — как прежде, когда em глифа 700 px и больше; меньше — пропорционально (точки — до 0,4 px, контур не тоньше).
- Лапка: Simp1e (https://gitlab.com/cursors/simp1e) — GPL-3.0; взять её рисунок — значит распространять плагин по GPL-3.0; это решение владельца, без него не берём. Своя лапка: пиксель или непрозрачный, или пустой (раньше полупрозрачные края белой каймы смешивались в серый ореол); маска курсора — 1 там, где пусто.

Typetester:
- Variable Axes — только в боковой панели, блок над OpenType Features: заголовок, справа на нём кнопка сброса (только оси, к значениям открытия начертания), по оси в строке. Подпись — имя и тег: `Optical size (opsz)`, `Parametric Uppercase Height (YTUC)` (имя зарегистрированной оси, иначе имя из шрифта, иначе только тег); приставки `VA: ` нет; подсказка — только когда подпись не помещается (обрезана многоточием).
- Кнопка сброса панели инструментов — только инструменты панели (выключка, бегунки); фичи и оси она больше не трогает.
- Подсказка кнопки боковой панели: `Show/Hide OpenType Features`, у variable-шрифта `Show/Hide Variable Axes and OpenType Features`.
- Наименьшая ширина бегунка — 150 px (было 100); третий ряд в узком окне остаётся.

Specimen:
- Оси — в панели `Variable Axes` над панелью инструментов, во всю её ширину. Кнопка справа на панели инструментов (только у variable-шрифта): Lucide panel-top-close, когда закрыта, panel-top-open, когда открыта; `[Cache] SpecimenAxes`. Справа в строке заголовка — кнопка сброса осей.
- Окно уже 1260 px: не больше двух колонок, бегунки от 150 px; нечётный — в левой колонке. Окно 1260 px и шире: колонок сколько поместится при 400 px; не шире 600 px.
- Панель выезжает снизу (180 мс) и уезжает вниз (140 мс); при выключенной анимации Windows — сразу.
- На панели инструментов остались Specimen size и Custom Text size; кнопка сворачивания рядов там больше не нужна.
- Подписи осей — как в Typetester (имя и тег, подсказка при обрезке): приставка `VA: ` раскрыта в заголовке панели.

Проверено: 84 теста; check x86_64/i686 без предупреждений; программная отрисовка: курсоры (увеличено, светлый и тёмный фон), панель в кривых (Inter «g» при открытии, DejaVu Serif «S» с масштабом), Typetester с Roboto Flex (оси в боковой панели; узкое окно — 3 ряда), Specimen с Roboto Flex (1100 px — две колонки, 1500 px — три, кадр выезда). Не проверено: в TC на Windows.

**23.12 (вечер) — версия 0.6.4 (номер — по слову владельца).**

Проверка владельца 0.6.3: верхний край панели, контур и масштаб узлов, ключи заливки, раскладка бегунков — в порядке; лапка в тёмной теме — рваный край.

- Неполадка COLRv1 (Noto-COLRv1-noflags.ttf, U+26A0 — серый квадрат под знаком): PaintComposite с режимом SRC_IN (фон — PaintSolid серый 20 % на весь ClipBox, источник — два слоя). Перевод COLRv1 в SVG (`color.rs`) знал только режимы смешивания (mix-blend-mode), режимы Портера–Даффа рисовал как обычное наложение — фон выходил серым квадратом. Теперь Clear, Src, Dest, DestOver, SrcIn, DestIn, SrcOut, DestOut, SrcAtop, DestAtop, Xor собираются масками SVG (`mask-type:alpha` — «где есть»; белый прямоугольник и фон, залитый чёрным через `filter:brightness(0)`, — «где нет»). Действует везде, где рисуются цветные глифы (таблица, предпросмотр, Coverage, панель в кривых).
- Лапка: гипотеза — край рвался из-за маски курсора: 0 под полупрозрачными пикселями смешивал их с чёрным. Возвращено сглаживание краёв (полупрозрачная белая кайма), маска 1 под всеми не вполне непрозрачными пикселями. Не проверено на Windows. Предложенные курсоры: hv33y/macOS-cursors — рисунки Apple (README: Apple User Agreement), взять нельзя; capitaine-cursors — LGPL-3.0 (от KDE Breeze); DMZ (GalliumOS) — CC BY-SA 3.0. Последние два можно взять с указанием авторства и лицензии — решение владельца.

Панель глифа в кривых:
- Масштаб — доля чертежа, вписанного в панель (100 % — глиф с метриками заполняют панель); так же его показывает `Zoom: N%` (раньше — пиксели на единицу шрифта). По умолчанию 50 % — `[Glyphs] OutlineZoom` (5–6400); изменённый запоминается в `[Cache] OutlineZoom`; при смене глифа масштаб остаётся, глиф снова посередине.
- Строка состояния внизу поверх чертежа (фон панели, линия сверху): слева Show nodes, посередине `Units Per eM: N`, справа `Zoom: N%`, кнопки больше/меньше (chevron-up/down), кнопка масштаба по умолчанию (Lucide rotate-ccw).
- По бокам кнопки предыдущего/следующего глифа (Lucide chevron-left/right): видны, когда мышь в 100 px от края чертежа.
- Плашки подписей метрик: по 3 px по бокам и 2 px снизу.
- Цветные глифы (COLR v0/v1, OpenType-SVG, CBDT, sbix): картинка из `Glyphs::render` в размере em вида (не больше 1024 px, крупнее — с плавным увеличением, билинейно по premultiplied BGRA), под направляющими; у глифа без контура габарит и ширина — по картинке (`Outline::image_box`); контур и узлы, если они есть у базового глифа, — поверх.

Typetester:
- Неполадка: при прокрутке боковой панели переключатели и бегунки рисовались выше неё, на панели вкладок (их пиксели резались по своей строке, не по панели). Теперь `widgets::limit` ограничивает их панелью.
- Полоса прокрутки боковой панели: бегунок можно тащить; под мышью шире и темнее; щелчок выше или ниже — на страницу.
- Боковая панель выезжает справа (180 мс) и уезжает (140 мс).
- Кнопка боковой панели синяя у variable-шрифта.
- Ряды ниже второго больше не занимают колонку кнопок справа.

Specimen: кнопка панели осей синяя; заголовок Variable Axes на 5 px ниже; один бегунок — ширины половины ряда.

Проверено: 84 теста; check x86_64/i686 без предупреждений; программная отрисовка: U+26A0 Noto COLRv1 без квадрата; панель в кривых — Inter «g» (строка состояния, кнопка листания), Noto COLRv1 U+1F600, EmojiOne (SVG) U+1F600 с узлами; Typetester (прокрутка, бегунок полосы); Specimen (один ряд осей). Не проверено: в TC на Windows (курсор, анимации, полоса прокрутки).

**23.12 (ночь) — версия 0.6.5 (номер — по слову владельца).**

Проверка владельца 0.6.4: COLRv1, OutlineZoom, кнопки листания, плашки, эмодзи, панель Typetester, полоса прокрутки, анимация, синие кнопки — в порядке.

- Specimen: в подзаголовке через ` · ` — `N faces` (в файле больше одного начертания) и `Variable` (у шрифта есть оси). Ключи `[Specimen] NFaces`, `VariableFont`.
- Glyphs, меню правой кнопки: своё окно (`popup_menu.rs`) — строки с иконкой Lucide clipboard-copy, цвета темы, тень окна (CS_DROPSHADOW). Мышь: строка под мышью подсвечена, щелчок выбирает, щелчок мимо закрывает. Клавиши: вверх, вниз, Home, End, Enter, Esc. Пока меню открыто, хук клавиш плагина клавиши не берёт. Если окно меню не создалось — меню Windows без иконок.
  - Строки: имя Unicode, `U+XXXX`, HTML (`&copy;` или `&#N;`), имя глифа, десятичный код; пустые и повторы пропускаются. Пример U+00A9: Copyright Sign / U+00A9 / &copy; / copyright / 169. Выбранная строка — в буфер обмена.
  - Где: ячейка таблицы (сначала выделяется), блок имён и кодов боковой панели, клавиша меню (у блока имён). Над открытой панелью в кривых меню нет.
- Курсор лапки: Capitaine cursors (KDE Breeze, LGPL-3.0, коммит 06c8843) — `cursors\capitaine-openhand.svg` и `capitaine-grabbing.svg` (светлый вариант: белая рука, тёмный контур, мягкая тень), рисуются из SVG под размер курсора системы. Файлы отдельные и заменяемые; тексты лицензий — `docs\LICENSE-Capitaine.txt`, `docs\LICENSE-GPL-3.0.txt`. Нет файлов — наша лапка.
- Панель в кривых: листание пропускает символы, которых нет в шрифте (включён Not covered); заголовок — имя ` · ` `U+код`, без имени — только код.
- Typetester: полоса прокрутки боковой панели под мышью — 6 px (была 8).

Ответы владельцу:
- Размытый эмодзи (CBDT, sbix): так и должно быть — это растровые картинки фиксированного размера (обычно 109 или 136 px), панель их увеличивает. Можно показывать без сглаживания (крупные пиксели) — по слову владельца.
- Команды «копировать код SVG», «сохранить SVG», «сохранить PNG»: всё есть — контур (FreeType + kurbo → путь SVG), COLRv1 → SVG (`color.rs`), документы OpenType-SVG, PNG (tiny-skia `encode_png`). Нужен только диалог сохранения файла Windows: функция `Win32_UI_Controls_Dialogs` в windows-sys (GetSaveFileNameW), новый crate не нужен.

Проверено: 84 теста; check x86_64/i686 без предупреждений; программная отрисовка меню (светлая и тёмная темы, 144 dpi) и курсоров Capitaine. Не проверено: в TC на Windows (меню, курсор, подзаголовок Specimen).

**24.12 — версия 0.6.6 (номер — по слову владельца).**

Проверка владельца 0.6.5: подзаголовок Specimen, лапка Capitaine, заголовок панели глифа, меню ПКМ, полоса прокрутки 6 px — в порядке.

- Меню ПКМ (`popup_menu.rs`) — по снимкам владельца (своё меню и меню Windows 11, 96 dpi): строки 22 px (были 30), разделитель 9 px, отступ сверху и снизу 4 px; окно слоистое (WS_EX_LAYERED, UpdateLayeredWindow): углы радиусом 4,5 px с рамкой 1 px, мягкая тень вместо CS_DROPSHADOW — гаусс 5 px, сдвиг 8 px вниз, 11 % чёрного у нижнего края в светлой теме (замер по снимку системного меню), 34 % в тёмной. Подсвеченная строка — скруглённая плашка. Неактивные строки — серым, не выбираются ни мышью, ни клавишами. Отрисовка тела и тени — `popup_menu::paint_body`, `widgets::menu_compose` (проверяются программной отрисовкой).
- Меню: на ячейке — всё; на блоке имён и кодов — копирование имён и кодов; на блоке предпросмотра — `SVG code` (в буфер), `SVG code to file`, `Picture to file` (иконка Lucide save). Клавиша меню — всё меню.
  - SVG (`Glyphs::glyph_svg`): единицы шрифта, ось y вниз, начало на базовой линии; viewBox — от 0 (или левого края рисунка) до ширины глифа и от ascender до descender (шире, если рисунок больше). Контур — путь из кривых шрифта при текущих значениях осей (kurbo `to_svg`). Цветные глифы — в цветах палитры 0, currentColor чёрный: COLR v1 и v0 — перевод графа в SVG (`color.rs`), OpenType-SVG — документ шрифта вложенным `<svg overflow="visible">`; документ на несколько глифов — глифы в `<defs>`, показан `<use href="#glyphN">`. Растровые глифы (CBDT, sbix, FON) — SVG нет, пункты серые.
  - PNG (`Glyphs::glyph_png`): прозрачный фон, em 512 px (`GLYPH_PNG_EM`), рамка как у SVG; цветные растровые — их самый крупный strike без масштабирования; растровые шрифты — свой размер.
  - Диалог «Сохранить как» Windows (GetSaveFileNameW; функция `Win32_UI_Controls_Dialogs` в windows-sys, новых crate нет). Имя по умолчанию — `<файл шрифта> U+00A9.svg` (без кода — имя глифа).
- Исправлено (было с 0.4): глиф из документа OpenType-SVG на несколько глифов, у корня которого есть viewBox, рисовался без масштаба документа (resvg `render_node` не применяет преобразования родителей) — в 15 раз мельче (проверено на шрифте, собранном из EmojiOne: два глифа в одном документе). Тест `glyph_of_shared_document_keeps_root_scale`.
- Панель глифа: цветной растровый глиф (CBDT, sbix) крупнее своего strike рисуется крупными пикселями (без сглаживания) — `Glyphs::strike`; мельче strike — как раньше.
- Typetester: бегунок полосы прокрутки боковой панели — #858585 (светлая тема), #959595 (тёмная), как у полос Windows; под мышью шире.
- README.md — файл владельца (24.12), добавлены благодарности: resvg/usvg, tiny-skia, kurbo, HarfRust, eot-parse, miniz_oxide, windows-rs, fontspector, Hyperglot, UCD, WHATWG, IANA, Lucide, Capitaine; концы строк CRLF, как у владельца.

Ответы владельцу о лицензиях (проверено по https://www.gnu.org/licenses/license-list.html, 24.12; не юридическое заключение):
- Capitaine (LGPL-3.0) с нашими библиотеками: по списку FSF совместимы с GPLv3 FreeType License, Apache-2.0, BSD-3-Clause, Expat (MIT), zlib, ISC, Unicode; MPL-2.0 — через свой раздел 3.3; LGPLv3 совместима с GPLv3. Конфликта нет. К тому же курсоры не входят в код плагина: это отдельные файлы, которые читаются при работе и заменяются пользователем; условия LGPL выполнены — тексты лицензий в `docs\`, авторство в NOTICE и README, SVG-файлы сами являются исходником.
- DMZ (CC BY-SA 3.0, сведения 0.6.4): отдельными файлами рядом с Capitaine — можно, каждый набор под своей лицензией; нужно авторство, ссылка на лицензию; изменённые (переведённые в другой формат) курсоры DMZ — тоже под CC BY-SA 3.0. Смешивать DMZ и Capitaine в одном файле нельзя без отдельной проверки. CC BY-SA 3.0 в прочитанной части списка FSF нет — совместимость с GPL не проверена (для отдельных файлов не нужна). Не проверено: лицензия именно репозитория GalliumOS/dmz-cursor-theme сейчас, есть ли там SVG-исходники.
- Лицензия самого плагина не выбрана (файла LICENSE нет) — решение владельца.

Проверено: 87 тестов; check x86_64/i686 без предупреждений; программная отрисовка: меню (96 dpi светлая и тёмная, 144 dpi с неактивной строкой) рядом со снимком системного; SVG и PNG для Noto COLRv1 U+26A0, EmojiOne U+1F600 и шрифта с общим документом, Inter «g», Noto Color Emoji U+1F600 (PNG; SVG нет) — SVG отрисованы resvg; панель глифа с Noto Color Emoji. Не проверено: в TC на Windows (слоистое окно меню, диалог сохранения, файлы в браузере и редакторах).

**24.12 (вечер) — версия 0.6.7 (номер — по слову владельца).**

Проверка владельца 0.6.6: меню ПКМ и новые пункты, эмодзи крупными пикселями, цвет полосы прокрутки — в порядке.

Решения владельца (24.12): лапки Capitaine остаются, DMZ не берём; лицензия плагина — MIT, если её позволяют лапки Capitaine в нашем виде (отдельные файлы со всеми упоминаниями), иначе GPL-3.0; Volantes (GPL-2.0) берём, если они не мешают выбранной лицензии; старый архив 20261223_223929 удалить (удалён 24.12, в корзине Диска 30 дней).

Разбор лицензий (тексты: docs\LICENSE-GPL-3.0.txt, docs\LICENSE-Capitaine.txt, GPL-2.0 из репозитория Volantes; не юридическое заключение):
- GPL-3.0 §5 (на ней стоит LGPL-3.0): «Inclusion of a covered work in an aggregate does not cause this License to apply to the other parts of the aggregate.» LGPL-3.0 §4 даже для Combined Work разрешает «terms of your choice» при уведомлении и копиях лицензий.
- GPL-2.0 §2: «mere aggregation of another work not based on the Program with the Program … on a volume of a storage or distribution medium does not bring the other work under the scope of this License.»
- Курсоры — отдельные SVG-файлы, не изменены (только переименованы), читаются при работе, заменяются любыми SVG через INI, без них плагин рисует свою лапку: код плагина на них не основан. Итог: MIT для плагина; Capitaine — LGPL-3.0, Volantes — GPL-2.0, каждый под своей лицензией, тексты в docs\, источники и авторы в cursors\README.md и NOTICE-libraries.txt; исходник SVG — сам файл.
- Volantes: в репозитории лицензия GPL-2.0 (текст без «or later» в README — считаем «только 2.0»), автор курсоров — Alexey Varfolomeev (AUTHORS); там же «Build script … Moded … from capitaine-cursors» — про сценарий сборки. Лапки Volantes на вид другие, чем у Capitaine (сравнение отрисовок) — не доказательство происхождения. Смешивать Capitaine и Volantes в одном файле нельзя (LGPL-3.0 и GPL-2.0-only несовместимы для одного произведения); отдельными файлами — можно.
- LICENSE.txt — MIT, правообладатель «The FontLister authors» (уточнить у владельца); Cargo.toml license = "MIT".

Сделано:
- Glyphs: Show Metrics → Metrics.
- Picture to file: размер — [Glyphs] PictureSize (512, 256, 128, 64, 32, 16; другое — 512), около стольких пикселей от ascender до descender (выше и ниже — больше); в меню `Picture to file (≈ N px)`; цветные растровые — strike, ближайший к нужному em; растровые шрифты — свой размер.
- Панель глифа: Show nodes → Nodes; переключатель Fill ([Cache] GlyphFill) — заливка цветом текста, Nodes серый, узлов нет; Space переворачивает заливку (при Fill — контур с узлами по положению Nodes).
- Кнопка «Лапка» (Lucide hand) слева от `Zoom`: нажата — перетаскивание мышью; при Space иконка синяя; отпущенный Space выключает и кнопку. Курсор-лапка — только над чертежом (не над строкой состояния). Подсказка — HandTip. Кнопки листания по краям при лапке не начинают перетаскивание.
- Лапки: файлы переименованы (capitaine-handopen.svg, capitaine-handgrabbing.svg), добавлены volantes-black-* и volantes-white-* (Volantes b13a4bb, openhand.svg и dnd-move.svg, без изменений), docs\LICENSE-Volantes.txt; [Glyphs] HandCursor, HandGrabbingCursor (имя в cursors\ или полный путь). Курсор — в размере файла × масштаб экрана (раньше — ¾ размера курсора Windows), горячая точка — середина рисунка; внешние картинки в SVG не загружаются.
- README.md — файл владельца (по алфавиту) + строка Volantes; CRLF.

Проверено: 87 тестов (новые проверки — в прежних тестах: PictureSize, HandCursor, GlyphFill в INI; PNG 256 и 16 px по высоте); check x86_64/i686 без предупреждений; программная отрисовка: панель с Fill (Nodes серый), Fill+Space (контур, синяя лапка), нажатая кнопка; курсоры Capitaine 24 px и Volantes 32 px на светлом и тёмном. Не проверено: в TC на Windows (курсоры не стандартного размера, кнопка, Space).

**25.12 — версия 0.6.8 (номер — по слову владельца).**

Проверка владельца 0.6.7: PNG (ключи, сохранение), лапки, переключатели Fill и Nodes — в порядке. Решения: архив 20261224_180213 удалить (удалён 25.12, корзина Диска 30 дней); правообладатель в LICENSE.txt — пока «The FontLister authors».

- Лапки Volantes — файлы 24 px (`openhand_24.svg`, `dnd-move_24.svg` из src/volantes_cursors и src/volantes_light_cursors, коммит b13a4bb), присланы владельцем и совпадают с исходными байт в байт. В 0.6.7 были взяты файлы без суффикса (32 px) — те, что сборка Volantes берёт для основного размера; 24 px — как у Capitaine.
- Панель глифа: меню ПКМ на чертеже — SVG code, SVG code to file, Picture to file (как блок предпросмотра); клавиша меню — то же в середине чертежа. Если Space отпустили, пока меню было открыто (меню забирает клавиши), заливка и Лапка возвращаются после меню.
- Кнопка «Лапка» на 6 px левее (16 px до надписи Zoom).
- Unicode 18.0.0 (финальные данные, Blocks-18.0.0 от 2026-07-08): `data/unicode.z` собран заново `tools/gen_unicode.py` из UnicodeData.txt, Blocks.txt, NameAliases.txt 18.0.0 и entities.json (WHATWG, 25.12). Было 346 блоков, 299 382 назначенных кода, 40 535 имён; стало 353, 312 389, 41 297. Новые блоки: Archaic Cuneiform Numerals, Bengali Supplement, Jurchen, Jurchen Radicals, Miscellaneous Symbols and Arrows Extended, Musical Symbols Supplement, Seal. Лицензия та же (Unicode License V3, текст совпадает). Почему было 17.0: данные собраны 09.12 по версии, которую я считал последней, сайт не проверил — ошибка; 18.0 вышла раньше.
- Coverage, Unsupported scripts и Unsupported languages (`coverage::filter`): «поддержан» = есть хоть один свой символ письменности (`Count::supported`); письменность поддержана, если поддержан хоть один её язык. Unsupported languages выключен — убирает неподдержанные языки, а письменность без языков уходит сама, поэтому второй переключатель тогда ничего не меняет (на 344 шрифтах системы — ни одного отличия). Unsupported scripts нужен, только когда Unsupported languages включён: убирает письменности целиком, оставляя неподдержанные языки внутри поддержанных. Это различие видно лишь у шрифтов с горсткой символов чужой письменности: на 344 шрифтах — 10 (FontAwesome: Latin 536 из 554 языков без поддержки; Noto Sans Syriac: Arabic 16 из 48; Noto Sans Chakma: Burmese 3 из 4). Решение — за владельцем.

Проверено: 87 тестов; check x86_64/i686 без предупреждений; программная отрисовка: строка состояния (кнопка «Лапка»), курсоры Volantes 24 px; сравнение переключателей Coverage на 344 шрифтах (harness covsw). Не проверено: в TC на Windows (меню на чертеже).

**25.12 (ночь) — версия 0.7.0 (номер — по слову владельца).**

Проверка владельца 0.6.8: меню ПКМ панели глифа, сдвиг Лапки — в порядке; новые диапазоны Unicode ещё не проверял. Решение: из Hyperglot убрать Unsupported scripts, оставить Unsupported languages.

- Coverage, Hyperglot: переключатель Unsupported scripts удалён (флаг, ключ [Cache] CoverageUnsupportedScripts, параметр `coverage::filter`); Unsupported languages выключенным убирает и письменности без поддержанных языков.
- Поиск Lister (Ctrl+F, F7, F3): экспорт `ListSearchDialog` (WLX SDK, TC 7+: LISTPLUGIN_OK — плагин сам; LISTPLUGIN_ERROR — диалог Lister и ListSearchText). Specimen и Typetester — плашка «Nothing to search on this tab.» под вкладками (иконка Lucide info, 2,5 с, затем гаснет 0,5 с; при смене вкладки убирается); Coverage — фокус в поле фильтра с выделением текста (открытая панель закрывается); Glyphs, Info — как было (диалог Lister).
- Coverage, Unicode (новый раздел):
  - Данные: `data/subblocks.z` (`tools/gen_subblocks.py` из NamesList.txt, Blocks.txt, UnicodeData.txt 18.0.0) и модуль `blocks.rs`. Символы — как считает Unicode: всё из UnicodeData без управляющих (Cc), Private Use (Co) и суррогатов (Cs) — 172 808, совпадает с официальным числом 18.0 (https://www.unicode.org/versions/Unicode18.0.0/). Блоков с символами — 347 (353 в Blocks.txt без 3 блоков Private Use и 3 блоков Surrogates). Названия блоков — Blocks.txt (в NamesList у некоторых другие: «Small Seal» вместо «Seal»). Поддиапазоны — подзаголовки `@` NamesList; прерванный и продолженный поддиапазон (то же имя в блоке) — один; примечания — строки `@+` под подзаголовком. Символы, которых NamesList не перечисляет (иероглифы CJK, Tangut, слоги хангыль), и блоки без подзаголовков (Todhri, Jurchen Radicals) — один поддиапазон без имени (показан именем блока).
  - Сводка: Unicode Version 18.0; Blocks in Database 347 (without Private Use and Surrogates); Characters in Database 172,808; справа (или ниже, если не помещается) Fully Covered Blocks, Partially Covered Blocks.
  - Список: Start (hex, шеврон), Block (ширина — [Coverage] BlockColumnWidth, % таблицы, 15–70, по умолчанию 35; не поместилось — «…» и подсказка с полным именем), Coverage (полоса и %). Сортировка — как в Hyperglot (`coverage::Sort`: Start = Column::Count, Block = Column::Name), по умолчанию Start ↓ без Coverage, [Cache] CoverageBlockSort. Поддиапазоны: Subblock, Coverage, Chars (n/m), без сортировки, от начала полосы блока; кнопка панели слева от имени (как у языков).
  - Панель блока: двойной щелчок по блоку или поддиапазону, Enter в фильтре при одном найденном поддиапазоне. Range, Coverage (N of M characters), полоса с %; по поддиапазону: заголовок (жирный) и n/m (серый), примечание курсивом, ячейки (комбинирующие — на пунктирном круге).
  - Фильтр: имя блока, имя поддиапазона (блок открывается с найденными), код (0410, U+0410: блок по началу — целиком, иначе поддиапазон с этим кодом). Подсказка поля — своя для Unicode.
  - Панель инструментов — пустая, той же высоты, что у Hyperglot.
  - Управляющие символы (C0, C1 controls) не входят ни в число, ни в списки: шрифты их не рисуют, Unicode их в общее число символов не включает.
- О программе: «Character names and blocks: Unicode 18.0».

Проверено: 89 тестов (blocks: база 172 808 / 347, Latin-1 Supplement, фильтр, сортировка); check x86_64/i686 без предупреждений; программная отрисовка (harness cov): Unicode — список с открытым блоком, панель Latin-1 Supplement, фильтр «cyrillic ext» (тёмная тема), сортировка Coverage ↑; Hyperglot с одним переключателем; плашка (note) светлая и тёмная. Не проверено: в TC на Windows (ListSearchDialog в 32 и 64 бит, фокус фильтра, плашка, курсив примечаний — в программной отрисовке курсива нет).

**26.12 — сборка 0.7.0 (номер — по слову владельца: «0.7.0», он не менялся).**

Проверка владельца 0.7.0: Unicode в целом хорошо; поиск Lister (Coverage — фокус в фильтр, Specimen и Typetester — плашка; x86 и x64), BlockColumnWidth, сортировка, фильтр, курсив — в порядке. Согласованы: 347 блоков, 172 808 символов, без C0/C1 controls, одна строка для блоков без поддиапазонов, кнопка панели у поддиапазонов.

- Плашка: светлые уголки за скруглением (тень обходила прямоугольник) — тень теперь по скруглённой форме (`widgets::shadow_round`).
- Шрифт IDAutomationHC39M.ttf не открывался в Coverage (OTF — открывался): в TTF нет Unicode-таблицы cmap, только Mac Roman (1,0) и Windows Symbol (3,0); FreeType брал первую (Mac Roman) и плагин считал коды не Unicode. Теперь (render.rs): Unicode-таблица; иначе Symbol (3,0) как в Windows — коды 0020–00FF и F020–F0FF = символы 0020–00FF; иначе Mac Roman, переведённая в Unicode (`mac_roman_char`); иначе первая как есть. TTF и OTF дают одно и то же (Basic Latin 95/95, Latin-1 Supplement 2/96). Действует на все вкладки.
- README.md: таблица всех сочетаний клавиш и мыши (HTML, по вкладкам), вместо прежней маленькой; по-английски, как остальной README.
- Specimen, Custom Text на месте: двойной щелчок по тексту — поле EDIT поверх (не ниже 6 строк, рамка цвета акцента), кнопка Apply справа внизу (подсказка ApplyTip), Ctrl+Enter — применить, Esc — отменить, Tab — символ табуляции, Ctrl+A — весь текст. Применённый текст — [Cache] CustomText (base64 UTF-8), [Specimen] Custom=0; custom.cfg не меняется; в меню custom.cfg ни один пункт не отмечен; выбранный пункт заменяет текст, ключ в [Cache] очищается, Custom = номер. Пустой текст при Apply — назад к custom.cfg. Поле скрыто, когда оно не помещается целиком на странице или открыта другая вкладка (текст не теряется). Табуляции в образцах: шаг — 4 пробела, рисуется пробелом (`specimen::layout`, Glyph.tab).
- Coverage, Unicode:
  - [Coverage] BlockColumnWidth по умолчанию 20.
  - Сводка: заголовки колонок Database и Font (полужирный, серый), числа обычным кеглем; Blocks in DB: 347 (w/o Private Use, Surrogates); Characters in DB: 172,808 (w/o controls, Private Use, Surrogates); Font: Fully Covered Blocks, Partially Covered Blocks, Database Characters N (% от 172 808), Private Use Characters N (% от 137 468 кодов Private Use).
  - Список: колонка Chars (n/m) справа, без сортировки; у поддиапазонов — % в конце полосы.
  - Панель из строки поддиапазона (кнопка или двойной щелчок): его заголовок подсвечен, как найденное во вкладке Info (pal.found); если он не виден сразу — панель прокручивается к нему.
  - Панель блока: Range и Coverage — числа крупным кеглем (Part::Figures); Range с hair-пробелами: 0080 .. 00FF.
  - Панель инструментов: переключатель Unsupported blocks ([Cache] CoverageUnsupportedBlocks) — блоки, где у шрифта нет ни одного символа.

Проверено: 91 тест (base64, шаг табуляции, CustomText в INI, Unsupported blocks); check x86_64/i686 без предупреждений; программная отрисовка: плашка (уголки), Unicode (сводка, Chars, %, панель с подсветкой и прокруткой, Figures, Unsupported blocks); Coverage TTF = OTF (harness cov). Не проверено: в TC на Windows (редактор Custom Text, кнопка Apply, табуляции, сохранение в INI).

**27.12 — версия 0.7.2 (номер — по слову владельца).**

Проверка владельца 0.7.0 (26.12): плашка, шрифт IDAutomation (открывается), Unsupported blocks, подсветка заголовка, оформление, Custom Text на месте — в порядке. Табуляция в редакторе — Ctrl+Tab (Tab забирает TC) — так и оставить.

- [Preferences] NumberFormat: system (региональные настройки Windows) или имя локали (en_US, ru_RU, de_DE …): разделитель тысяч и десятичный знак — от Windows (GetLocaleInfoEx, LOCALE_STHOUSAND, LOCALE_SDECIMAL; «_» → «-»); неизвестная Windows локаль — «,» и «.»; обычный пробел заменяется неразрывным. Действует на числа Coverage (`coverage::grouped`, проценты с десятыми, speakers), подзаголовок Specimen (N glyphs) и H3 вкладки Glyphs («All Glyphs: 6,253» — раньше без разделителя). По умолчанию system.
- Шрифты с cmap Windows Symbol (3,0): коды F020–F0FF теперь остаются (Private Use) и вдобавок читаются как 0020–00FF — у IDAutomationHC39M.ttf 127 Private Use Characters, как у OTF.
- Coverage, Unicode, сводка: Private Use Characters — третья колонка под общим заголовком Font (строка 1 — вровень со строкой 1 второй колонки; не помещается — под второй); проценты Database Characters и Private Use Characters — от числа символов шрифта: «N (M% of font characters)».
- Shift+щелчок по письменности или блоку — раскрыть или свернуть все (Hyperglot и Unicode; как станет та, по которой щёлкнули).
- [Coverage] SubblockColumnWidth (% таблицы, 15–70, по умолчанию 25): ширина колонки Subblock; длинное имя — «…» и подсказка.
- Панель блока: щелчок по любому месту панели снимает подсветку заголовка.
- README: Ctrl+Tab в редакторе Custom Text, Shift+щелчок, снятие подсветки.

Проверено: 91 тест; check x86_64/i686 без предупреждений; программная отрисовка (harness cov): IDAutomationHC39M TTF и OTF — 127 Private Use; сводка в три колонки (1300 px) и с третьей под второй (1000 px); Shift+щелчок — 2 915 поддиапазонов раскрыты, повторно — 0; Hyperglot — 790 языков; неразрывный пробел и запятая в числах; подсветка гаснет после щелчка по панели. Не проверено: в TC на Windows (NumberFormat из локали Windows).

**27.12 (вечер) — версия 0.7.3 (номер — по слову владельца).**

Проверка владельца 0.7.2: NumberFormat, Private Use IDAutomation TTF, сводка в три колонки, Shift+щелчок, SubblockColumnWidth, снятие подсветки — в порядке.

- Glyphs: двойной щелчок по предпросмотру боковой панели открывает панель глифа с тем же глифом.
- Glyphs: боковая панель закрывается и открывается кнопкой справа на панели инструментов (иконки и анимация, как в Typetester: выезд 180 мс, уезд 140 мс), [Cache] GlyphPanel. Переключатели Unicode Ranges и Not covered теперь всегда справа, перед кнопкой. Поле фильтра диапазонов и его полоса прокрутки скрыты, пока панель едет.
- Coverage/Unicode: «(M% of font chars)».
- Coverage: после Shift+щелчка строка, по которой щёлкнули, остаётся на том же месте экрана (и выделена).
- Шапки (закреплённая область над прокруткой, серая линия 1 px внизу во всю ширину):
  - Specimen: H1 и SH; [Specimen] SHMarginBottom (по умолчанию 10) — от низа SH до линии; H1Margin как прежде; поле H2 сверху — от линии.
  - Glyphs: H1 и H3; низ H1Margin — до линии; поле H2 сверху — от линии (без «схлопывания» полей); открытая боковая панель ограничивает шапку справа.
  - Info: H1; низ H1Margin — до линии. Блок заголовка — над содержимым (отрицательная координата страницы), поиск и меню ПКМ по заголовку работают; линия — до правого края окна над полосой прокрутки.
  - Coverage: [Coverage] H1, H1Margin (12, 10 — как было), H1LightColor, H1DarkColor.
- docs/COLORS.md — список всех цветов (палитра, INI, заданные в коде) с тем, что они раскрашивают, и предложение объединить их до 11 на тему.

Проверено: 91 тест; check x86_64/i686 без предупреждений; программная отрисовка: Specimen (шапка, прокрутка), Glyphs (шапка, панель открыта и закрыта, кнопка, переключатели; harness gly с заглушками GDI), Info (шапка, прокрутка; harness inf). Не проверено: в TC на Windows (анимация панели Glyphs, щелчки по шапкам, Shift+щелчок с прокруткой).

**27.12 (ночь) — версия 0.7.4 (номер — по слову владельца).**

Проверка владельца 0.7.3: всё в порядке. Найдена неполадка редактора Custom Text на месте.

- Specimen, редактор Custom Text на месте:
  - Причина «ничего не происходит»: редактор (не ниже 6 строк и кнопка Apply под ним) показывался, только если целиком помещался на странице; у нижнего края страницы места не было — редактор создавался скрытым.
  - Теперь при открытии под страницей добавляется место (SpecimenView.extra), и страница прокручивается так, что редактор и Apply видны целиком. В низком окне высота редактора уменьшается до места на странице (не меньше 2 строк).
  - Причина «смещён вверх»: место редактора считалось до того, как прокрутка поправлялась под новую высоту страницы (после удаления панграммы). Теперь место считается после прокрутки (update_scrollbar).
  - Фокус — в редакторе сразу (он виден в момент SetFocus). Esc на вкладке Specimen закрывает открытый редактор, даже если фокус ушёл из него.
- Подсказки Specimen: Choose the pangram, Delete the pangram, Add a pangram.
- FontLister.ini: изменения и раньше писались только при закрытии окна, но каждый ключ — отдельной записью файла. Теперь Store копит изменения в памяти и пишет файл один раз при закрытии окна (Store::flush в WM_DESTROY).
- Glyphs, панель инструментов: Unicode Ranges и Not covered — слева (от края таблиц, 20 px), Cell Size — справа перед кнопкой боковой панели (до 320 px).
- Отступ H1 в Glyphs и Info — как в Coverage: только H1Margin от панели вкладок (убран скрытый добавочный отступ 8 px). Чтобы вид по умолчанию не изменился, H1Margin по умолчанию в [Glyphs] и [Info] — 8, 6 (было 0, 6 + скрытые 8). Specimen не менялся: там к H1Margin добавляются 12 px.

Проверено: 91 тест; check x86_64/i686 без предупреждений; программная отрисовка (harness): при H1Margin=0, 10 H1 в Coverage, Glyphs и Info на одной высоте; панель инструментов Glyphs при открытой и закрытой боковой панели. Не проверено: в TC на Windows (редактор Custom Text у нижнего края, после удаления панграммы, Esc; одна запись INI при закрытии) — редактор и запись INI работают только в Windows, стенд их не рисует.

**28.12 — версия 0.8.0 (номер — по слову владельца).**

Проверка владельца 0.7.4: редактор после удаления панграммы, Esc без щелчка, запись INI при закрытии, подсказки, панель Glyphs, отступ H1 — в порядке. У нижнего края — мигание при открытии и исчезание редактора при прокрутке колёсиком.

- Specimen, редактор Custom Text:
  - Открывается без мигания: на время подготовки (место под страницей, прокрутка, редактор) окно не рисуется (WM_SETREDRAW), потом рисуется один раз вместе с редактором (RedrawWindow … RDW_ALLCHILDREN | RDW_UPDATENOW).
  - Не исчезает при прокрутке: показан, пока хоть часть его на странице; часть над шапкой и под панелью инструментов срезается (SetWindowRgn); рамка и кнопки рисуются в границах страницы, щелчки по ним — только на странице.
  - Кнопка Cancel справа от Apply (как Esc), с подсказкой; Apply и Cancel — под правым краем редактора.
- Specimen: убран скрытый отступ 12 px над H1 (как в Coverage, Glyphs, Info); по умолчанию [Specimen] H1Margin=12, 6 — вид не изменился.
- Glyphs: H1 и H3 обычного начертания рисуются через DrawText, как в Coverage, Specimen и Info (ExtTextOut давал другой зазор, заметный в «Re» слова Regular); ширина H3 для выравнивания вправо — тоже по DrawText (gdi::draw_width). Small caps — по-прежнему кусками.
- Файлы .fon:
  - Растровые грани в Specimen увеличиваются в целое число раз, ближайшее к размеру Specimen (Glyphs::bitmap_zoom, render_zoom: пиксель → квадрат z×z, остаются чёткими); раньше — всегда в своём размере (6, 8, 12 px). Typetester не менялся: там растровый шрифт по-прежнему в своём размере.
  - Грани с одинаковыми семейством и начертанием (Terminal Regular ×6 в app850.fon) получают размер в пикселях после имени: «Terminal Regular 7×12» (пропорциональный шрифт: «12 px»). Тест fon_faces_of_one_name_get_sizes.
- Цвета (решение владельца по docs/COLORS.md):
  - danger → caution; link объединён с accent (в тёмной теме ссылки теперь #4CC2FF вместо #6CB8FF; под мышью ссылка Coverage — accent + 16 % text); красный Coverage (#E81123) → caution.
  - 13 красок темы в [ThemeLight] и [ThemeDark] (одни ключи: Back, Text, Dim, Line, Bar, Head, Boxed, Accent, Hover, Found, Warn, Ok, Caution); значения по умолчанию — config::THEME_COLORS (из них же gdi::palette_of). own и shared — по-прежнему в [Coverage].
- Вкладка Settings (settings_page.rs):
  - Заголовок Theme (как заголовки боковой панели Typetester), таблица Scope, Light, Dark, Info.
  - Light и Dark: квадратик с цветом и код #RRGGBB. Щелчок по коду — поле ввода на месте (#RRGGBB, RRGGBB или #RGB; Enter или щелчок в другом месте — принять, Esc — отменить; пусто — цвет по умолчанию; не цвет — без изменений). Щелчок по квадратику — системный диалог выбора цвета (ChooseColor, все цвета открыты; свои цвета диалога помнятся, пока окно открыто).
  - Новый цвет действует сразу на все вкладки (если это тема, которая сейчас включена); в INI — при закрытии окна, только изменённые ключи.
  - ⓘ в правом верхнем углу: колонка Info с объяснениями; [Cache] SettingsInfo (по умолчанию 0).
  - Подсказки: у кода — цвет по умолчанию и пометка «изменён»; у квадратика и ⓘ.
- docs/COLORS.md: решение 0.8.0 (раздел 5), таблица палитры обновлена.

Проверено: 94 теста; check x86_64/i686 без предупреждений; программная отрисовка (harness): Settings светлая и тёмная, с колонкой Info и без, подсказки кода и ⓘ; Specimen app850.fon (грани 4×6 и 7×12) и app932.fon; шапки Glyphs и Specimen. Не проверено: в TC на Windows (мигание и срез редактора при прокрутке, Cancel, поле ввода кода, диалог цвета, смена цвета на лету, кернинг H1 в Glyphs, запись [ThemeLight]/[ThemeDark]).

**28.12 (ночь) — версия 0.8.1 (номер — по слову владельца).**

Проверка владельца 0.8.0: мигание при открытии редактора, исчезание при прокрутке, Cancel, отступ H1 в Specimen, H1 в Glyphs, файлы .fon, вкладка Settings — в порядке.

- Specimen, редактор Custom Text:
  - Без вспышки при закрытии (Esc, Cancel, Apply): пока редактор уничтожается и страница раскладывается заново, окно не рисуется (WM_SETREDRAW), потом рисуется один раз. Причина вспышки: место редактора на миг оставалось неотрисованным.
  - У Apply и Cancel нет всплывающих подсказок (ключи ApplyTip, CancelTip убраны).
  - Полоса прокрутки редактора — в цветах темы (SetWindowTheme DarkMode_Explorer / Explorer, при смене темы тоже).
- H1: функция отрисовки оставлена DrawText во всех вкладках. Причина: DrawText переносит длинное имя шрифта на следующую строку (Info, gdi::WRAP) и обрезает его многоточием (Coverage, DT_END_ELLIPSIS); ExtTextOut делает только одну строку без многоточия. Гипотеза о разнице зазоров (не проверена в Windows): DrawText учитывает кернинг шрифта (пара R–e), ExtTextOut без флагов — нет.
- Settings: строки плотнее (поля строки 4 px сверху и снизу, строка не ниже 32 px).
- Settings, раздел General (над Theme) — все настройки [General], колонки Scope, Value, Info (Info — по ⓘ, как у Theme):
  - Interface theme: кнопки Total Commander | Light | Dark (сразу; Total Commander — по последнему флагу тёмного режима от Lister).
  - Language: меню — English (built in) и файлы langs\*.lng (имя — из строки «; Language:» файла); интерфейс переводится сразу.
  - Number format, Interface font, Interface font size: поля ввода на месте (как коды цветов); пусто — system / шрифт Windows / размер Windows (показаны серым: «Windows: Segoe UI», «Windows: 9»); неверное значение — без изменений; всё перерисовывается сразу.
  - Diagnostic log: переключатель (сразу).
  - widgets::Segmented — на любое число частей (const N).
  - Поле ввода принимает сообщение «принять/отменить» только от себя (wparam = HWND поля): иначе потеря фокуса старого поля закрывала новое.
- [Preferences] → [General] (возражений нет: Settings + General последовательнее). Ключ, которого нет в [General], читается из [Preferences] (INI до 0.8.1); запись — в [General]. Тест general_and_old_preferences. Шаблон языка и комментарии — [General].

Проверено: 95 тестов; check x86_64/i686 без предупреждений; программная отрисовка Settings (General и Theme, светлая и тёмная, с Info и без). Не проверено: в TC на Windows (вспышка при закрытии, тёмная полоса прокрутки редактора, меню языка и перевод на лету, смена шрифта и размера, кнопки темы, журнал, запись [General]).

**30.12 — версия 0.8.2 (номер — по слову владельца).**

Проверка владельца 0.8.1: редактор закрывается без вспышки, у Apply и Cancel нет подсказок, полоса прокрутки редактора в цветах темы — в порядке. Ровные зазоры букв в H1 не нужны: H1 оставлен как есть.

- Specimen, редактор Custom Text:
  - Срез по странице теперь делает окно-держатель (STATIC, WS_CLIPCHILDREN | WS_CLIPSIBLINGS) размером с видимую часть редактора; EDIT — его дочернее окно со сдвигом y − top. SetWindowRgn убран. Держатель передаёт родителю WM_CTLCOLOREDIT, WM_COMMAND и WM_MOUSEWHEEL.
  - При прокрутке с открытым редактором страница и редактор рисуются сразу вместе (RedrawWindow RDW_UPDATENOW | RDW_ALLCHILDREN).
  - Гипотезы, не проверены в Windows: мигание — SetWindowRgn(…, TRUE) на каждом шаге прокрутки перерисовывал редактор; наезд на панель инструментов — тема окна (SetWindowTheme, 0.8.1) сбрасывала регион.
  - Шеврон выбора текста скрыт, пока редактор открыт (SpecimenView::editing).
- Вкладка Settings — новая разметка по эскизу владельца (SKETCH_SETTINGS_LAYOUT.png):
  - Без подсказок, без пояснений, без ⓘ; [Cache] SettingsInfo больше не читается и не пишется; колонки Info и Value убраны.
  - Две колонки; ось между ними — по середине окна. Широкое окно — поля шире; узкое — горизонтальная полоса прокрутки (Shift+колесо, наклон колеса).
  - General: Interface Theme, Number Format (● System / ○ поле локали), Interface Font (меню + −/+ размер, pt) слева; Language, Diagnostic Log справа.
  - Выпадающие списки — меню TrackPopupMenu с галочкой у текущего значения. Списки шрифтов — все семейства Windows (EnumFontFamiliesExW, без «@», по алфавиту); у Interface Font первая строка — «Windows (Segoe UI)».
  - Number Format: локаль помнится, пока выбран System; ○ без локали открывает поле ввода; пустая локаль = system.
  - Theme: две таблицы Scope / Light / Dark (7 и 6 строк), линия под заголовком и внизу.
  - Specimen: Headword 1, Subheadword, Headword 2 — Font (шрифт, насыщенность, вариант, размер pt), Color (Light, Dark), Margins (Top, Bottom px; у Subheadword — только Bottom). Default Specimen Text Size, Default Custom Text Size (0 = Off; ниже 8 — Off), .notdef Glyph (Font | Box). Всё действует сразу; в INI — при закрытии окна, только изменённые ключи [Specimen] (H1, H1Margin, H1LightColor, H1DarkColor, SH, SHLightColor, SHDarkColor, SHMarginBottom, H2, H2Margin, H2LightColor, H2DarkColor, SpecimenSize, CustomTextSize, NotDef).
  - Числа: −/+ и правка на месте щелчком по числу (Enter — принять, Esc — отменить, пусто — значение по умолчанию, неверное — без изменений). Пределы: размер шрифта интерфейса 6–36, заголовков 5–96, отступы 0–200, размеры текста 8–144.
  - HeadingStyle::to_text / margin_text, config::weight_text; тест heading_text_round_trip.
  - Ключи языка: раздел Settings переписан (GeneralTitle, Gen*, Spec*, Weight100–Weight900, Variant*, NotDef*); убраны *Info, ColValue, ColInfo, SettingsInfoOn/Off, ColorCodeTip, ColorChanged, ColorPickTip, GenDefault, GenFontSize.

Проверено: 96 тестов; check x86_64/i686 без предупреждений; программная отрисовка (harness): Settings светлая и тёмная 1006×954 — совпадает с эскизом; узкое окно 600×700 с горизонтальной полосой и сдвигом. Не проверено: в TC на Windows (мигание и наезд редактора при прокрутке, меню шрифтов, поля ввода чисел, горизонтальная прокрутка, запись [Specimen]).

**31.12 — версия 0.8.3 (номер — по слову владельца).**

Проверка владельца 0.8.2: редактор Custom Text не мигает и не наезжает на панель инструментов, шеврон скрыт — в порядке. Цвета Subheadword — прежние (цвета на эскизе были заглушками).

- Панели инструментов Specimen, Coverage, Info — 44 px вместе с серой линией 1 px, как в Glyphs (было 52).
- Specimen, панель Variable Axes: от базовой линии заголовка до верхнего края панели (без линии 1 px) — 18 px (было 26).
- Specimen: линия под H2 кончается за 20 px до полосы прокрутки, когда она есть (Geo::right).
- Вкладки Settings и About убраны. После Typetester — кнопка с иконкой Lucide `menu`; меню (popup_menu, при сбое — TrackPopupMenu): Settings (иконка sliders-horizontal), About (info). [Cache] Tab=settings / about из старых INI — открывается вкладка по умолчанию.
- Settings — отдельное окно (модуль viewer/settings_window.rs, класс FontListerPanel, WS_POPUP + WS_EX_TOOLWINDOW, тень CS_DROPSHADOW, владелец — корневое окно TC):
  - Рамка, строка заголовка 42 px, кнопка закрытия — как у панелей плагина; шрифт заголовка — в 1,5 раза больше шрифта интерфейса.
  - Размер — по содержимому (самый большой раздел), не больше рабочей области экрана; первый раз — по центру окна плагина, потом — там, где закрыли (пока окно плагина открыто).
  - Перемещение — за строку заголовка; размер — за края (6 px, WM_NCHITTEST), не меньше заголовка и списка разделов (WM_GETMINMAXINFO). Узкое или низкое окно — полосы прокрутки; колесо, Shift+колесо, стрелки, PgUp/PgDn, Home/End.
  - Разделы слева: General, Themes, Specimen (заголовок «Theme» переименован в «Themes»).
  - General — одна колонка по эскизу: Language, Interface Theme, Number Format, Interface Font (шрифт, −/+ размер, pt), Diagnostic Log (путь серым).
  - Themes — одна колонка (одна таблица Scope / Light / Dark, 13 строк).
  - Specimen — по эскизу: размеры текста и .notdef, затем Headword 1, Subheadword, Headword 2 с линией от заголовка до правого края. У Headword 2 — Background (переключатель; вкл. — справа цвета Light и Dark, выкл. — скрыты; цвета помнятся до следующего включения, первый раз — цвет Background темы) и Border Bottom.
  - Всё действует сразу, видно в окне плагина за окном Settings. Esc — закрывает поле ввода, иначе окно.
  - Закрытие окна плагина закрывает Settings и About.
  - Запись в INI — при закрытии окна плагина: добавлены [Specimen] H2LightBackColor, H2DarkBackColor (пусто — без полосы), H2Border.
- About — маленькое окно того же вида (перемещается за заголовок, размер не меняется): версия и строки AboutText. Улучшение — потом, по слову владельца.
- Ключи языка: убраны Tabs/TabSettings, TabAbout; добавлены Tabs/MenuSettings, MenuAbout, Settings/SpecBackground, SpecBorder.

Проверено: 96 тестов; check x86_64/i686 без предупреждений; программная отрисовка (harness): окно Settings — General, Themes, Specimen (светлая и тёмная, Background вкл./выкл.) совпадает с эскизами; узкое окно 420×300 с двумя полосами; About; Specimen — панель инструментов 44 px, базовая линия Variable Axes 18 px. Не проверено: в TC на Windows (меню, тень окна, перемещение и изменение размера, Esc, полосы прокрутки, изменения на лету, запись новых ключей).

**31.12 — версия 0.8.3, доработки (номер прежний: 0.8.3 уже стоял).**

Проверка владельца первой части 0.8.3: панели 44 px, 18 px у осей, поле 20 px у линии H2, окна Settings и About — в порядке.

- Панели инструментов Specimen, Coverage, Glyphs, Info — 48 px вместе с линией 1 px (specimen_page::TOOLBAR_H; Coverage и Info — отступ 9 px сверху и снизу).
- Панель Variable Axes: заголовок и кнопка сброса на 2 px ниже — 20 px от верхнего края панели до базовой линии.
- Меню кнопки `menu`: Settings и About без иконок (popup_menu::Item::text; колонка иконок — только если у строки есть иконка). Иконка sliders-horizontal удалена.
- [Glyphs] H3, H3LightColor, H3DarkColor, H3Text переименованы в Label, LabelLightColor, LabelDarkColor, LabelText; старые ключи читаются, если новых нет. LabelText: 0 — надписи нет; пусто или 1 — «All Glyphs: N» (перевод AllGlyphs); другое — как есть, %N — число глифов (старый H3Text: пусто — надписи нет). Settings::glyph_label: Option<String>; config::label_text / label_value.
- Окно Settings:
  - Открывается всегда 686 × 474 px (с рамкой), там, где закрыли; появляется и исчезает плавно (AnimateWindow AW_BLEND 150 мс, рисование через WM_PRINTCLIENT). About — так же. При закрытии окна плагина — сразу, без анимации. Без анимаций Windows (gdi::animations_on) — без них.
  - Перемещение за заголовок — своё (SetCapture, SetWindowPos), не HTCAPTION: над заголовком — наша лапка (hands[0], [Glyphs] HandCursor), при захвате — сжатая (hands[1]). Так же у About.
  - Активный раздел слева — ещё и жирным (шрифт bold, как у вкладок окна плагина); ширина списка — по жирному.
  - Заголовки групп (Headword 1 …) — Semibold шрифта интерфейса: вес 600 его семейства, иначе семейство «<шрифт> Semibold» / «Demibold» (так Windows называет Segoe UI Semibold), иначе Bold (settings_window::semibold_font, PageFonts::head).
  - Интерлиньяж: 33 px между базовыми линиями настроек, 37 px от последней настройки группы до заголовка следующей, 33 px от заголовка до первой настройки.
  - Themes: нижняя линия убрана; строки 27 px (было 25) — таблица входит в окно 686 × 474 без прокрутки. При открытии таблица растянута на ширину страницы: Scope у левого края, Light / Dark — у правого; дальше размер окна ширину таблицы не меняет (SettingsView::themes_w).
  - General: «English (built in)» — цветом dim, только встроенный английский (General::language_builtin); подсказка Number Format — 50 % dim с фоном; up-down Interface Font — по правому краю поля локали, список шрифта — до него с зазором 14 px.
  - Specimen: список .notdef шириной с up-down.
  - Линии заголовков на всех страницах — не короче строки Font (как на эскизах).
  - Правое поле страницы уступает до 12 px, прежде чем появится горизонтальная полоса (не бывает полосы из-за 1–5 px).
  - Новые разделы по эскизам: Coverage, Glyphs, Info, Typetester (порядок: General, Themes, Specimen, Coverage, Glyphs, Info, Typetester).
    - Coverage: Unicode — Block Column Width, Subblock Column Width (в %, 15–70: так в коде и INI, на эскизе — pt); Coverage bars — Base Set, All Sets (Light, Dark); Headword 1.
    - Glyphs: Glyph Table — Show <reserved> glyphs, Show <control> glyphs, Always Show <controls> (подсказка 50 % dim; запись диапазонами: 001C-001F); Headword 1, Headword 2; Label All Glyphs — Show, Text (пусто — «All Glyphs: %N» цветом dim), Font, Color; Show выкл. — Text, Font, Color сворачиваются (160 мс, текст помнится до включения), следующая группа подтягивается; Glyph Panel — Outline Fill, Default Glyph Zoom (в %, шаги 5 … 6400), Hand Cursor, Hand Grabbing Cursor (фигурная скобка и «[cursors] folder.»); Glyph Export — Picture Size.
    - Info: Fold Lines (1–20), Tables Layout (Default, Compact, Dense, Height), Headword 1–3. У Headword 2 на эскизе только Bottom, но в INI у всех трёх есть Top и Bottom — показаны оба.
    - Typetester (заводские значения [Typetester]): Characters — Default Size (pt), Default Tracking (1/1000 em — единица кода и INI, на эскизе — em); Paragraphs — Default Align, Default Leading (%), Default Indent, Default Space After (em). Шаги: размер 1, трекинг 10, интерлиньяж 5, отступы 0,1.
  - Всё действует сразу; в INI при закрытии окна плагина — только изменённые ключи: [Coverage] H1, H1Margin, H1LightColor, H1DarkColor, BaseSet…/AllSets…Color, BlockColumnWidth, SubblockColumnWidth; [Glyphs] H1/H2 (с Margin и цветами), Label, LabelLightColor, LabelDarkColor, LabelText, ShowReserved, ShowControls, AlwaysShowControls, OutlineFillLightColor, OutlineFillDarkColor, OutlineZoom, PictureSize, HandCursor, HandGrabbingCursor; [Info] H1–H3 (с Margin и цветами), FoldLines, TablesLayout; [Typetester] Align, Size, Leading, Tracking, Indent, SpaceAfter.
  - settings_page: весь Settings вместо SpecimenSettings, HeadId (Spec, Cov, Glyph, Info), разметка через Page (row, title, heading); config::code_points_text, TablesLayout::ALL / to_text; тест code_points_round_trip.
- Ключи языка: Settings/UnitPercent, UnitEm, UnitMilliEm, SpecH3, CoverageTitle, Cov*, GlyphsTitle, Gly*, InfoTitle, InfoFold, InfoTables, Tables*, TypetesterTitle, Tt*.

Проверено: 97 тестов; check x86_64/i686 без предупреждений; программная отрисовка (harness): все 7 разделов 686 × 474, светлая и тёмная; Label вкл., выкл. и на середине сворачивания; попадания мыши в новые элементы; Specimen — панель 48 px, базовая линия осей 20 px. Не проверено: в TC на Windows (анимации окон и сворачивания, лапка над заголовком и перетаскивание, Semibold, запись новых ключей, смена курсоров на лету).

**01.01 — версия 0.8.5 (номер — по слову владельца).**

Проверка владельца 0.8.3 (доработки): панели 48 px, оси 20 px, меню без иконок, анимация окон, лапка в заголовке, жирный раздел и Semibold, размер 686 × 474, 33/37 px, сворачивание Label — в порядке. Отступления 0.8.3 он проверит позже.

- Меню: «Settings...», «About...» (его правка i18n.rs и template.lng); по тому же правилу Windows (команда открывает окно) — «SVG code to file...», «Picture to file... (≈ %1 px)» в меню глифа. Заголовки окон и окна сохранения — без троеточия: i18n::title убирает «...» и «…» (тест titles_without_dots).
- Coverage: открытая панель языка и блока — от нижнего края панели вкладок до линии панели инструментов (нижняя линия рамки — линия панели), как панель глифа на Glyphs; поля слева и справа прежние. Страница под открытой панелью не рисуется (имя шрифта и его линия не видны по бокам); тень — только по бокам. Появление и исчезновение — только прозрачностью: сдвиг на 16 px выходил бы за панель инструментов. Кнопки Hyperglot / Unicode под открытой панелью не отвечают мыши.
- Settings открывается с разделом активной вкладки: Specimen, Coverage, Glyphs, Info, Typetester (settings_page::section_of_tab), прокрутка сверху. Уже открытое окно только выходит вперёд.
- Поля кодов #RRGGBB на 8 px шире (code_box: код + 20 px) — на всех страницах и в Themes; решётка при редактировании не обрезается (не проверено в TC).
- Начертание 400 в списках — «Regular» (было «Normal»); в INI по-прежнему normal (как в CSS), regular тоже читается.
- Начертания заголовков работают со всеми весами, которые есть у шрифта: Windows хранит часть весов отдельными семействами («Segoe UI Light», «Segoe UI Semilight», «Segoe UI Black»), и шрифт по имени семейства получал только Regular, Semibold и Bold. Теперь gdi::style_font берёт вес из семейства и из семейств «<шрифт> <слово веса>» (config::is_weight_family: Thin, Light, Semilight, Medium, Semibold, Black, Heavy …; не «Segoe UI Emoji», не «Arial Narrow») по правилам CSS (config::nearest_weight: 400–500 — сначала до 500, потом легче, потом тяжелее; легче 400 — сначала легче; тяжелее 500 — сначала тяжелее). Веса, которого у шрифта нет, не бывает: у Segoe UI Thin и Extra Light — как Light, Medium — как Regular, Extra Bold — как Black. Тяжелее, чем есть в семействе, — Windows утолщает сама (как раньше). Найденное запоминается до конца работы TC (список семейств — тоже). Так же — Semibold заголовков окна Settings (settings_window::semibold_font). Тест weights_of_windows.
- Esc при открытом списке Settings закрывает список, следующий — окно: перехват клавиш пропускает клавиши, пока открыто меню Windows (GetGUIThreadInfo, GUI_INMENUMODE / GUI_POPUPMENUMODE).
- Glyphs → Glyph Panel: справа от Hand Cursor и Hand Grabbing Cursor — фигурная скобка «}» (знак объединения): дуги радиусом 4 px и остриё посередине, линия со сглаживанием, как у иконок (icons::brace, тест brace_shape); цвет — 43 % текста (сглаженная линия светлее прежней ступенчатой).
- Версия 0.8.5 (Cargo.toml, Cargo.lock).

Проверено: 100 тестов; check x86_64/i686 без предупреждений; шаблон языка пересобран (его комментарии к MenuSettings/MenuAbout теперь с троеточием); программная отрисовка: панель языка Coverage (светлая), Settings → Glyphs со скобкой (светлая и тёмная), Themes с широкими полями — без прокрутки в 686 × 474. Не проверено: в TC на Windows (веса Segoe UI, Esc в списках, поле кода при редактировании, выбор раздела при открытии).

**01.01 — версия 0.8.6 (номер — по слову владельца).**

Проверка владельца 0.8.5: троеточие в меню, края панели Coverage, раздел Settings по вкладке, ширина #RRGGBB, Esc, скобка курсоров — в порядке. Ответы на отступления 0.8.5: ширины Block/Subblock в % — верно; Top и Bottom у Headword 2 — верно; строка Themes 27 px — пока оставить; поле 12 px — да; Default Glyph Zoom — шаг 1 (не по ступеням); Default Tracking — шаг 1 (не 10); сдвиг панели Coverage на 16 px вернуть, но так, чтобы панель вставала на своё место, как панель глифа на Glyphs.

- Свойства шрифта заголовков переписаны (`fontstyle.rs` — без Windows, с тестами; `fontlist.rs` — шрифты Windows):
  - В окне Settings — слова диалога шрифтов Windows: Font (font-family), Font Style (font-weight), Font Case (font-variant); в INI — слова CSS; перевод между ними — fontstyle.
  - Font: список семейств строит плагин: имя шрифта без слов начертаний («Segoe UI Light», «Segoe UI Black» → Segoe UI; «Sitka Text Light» и «Sitka Display Bold» → два семейства). Слова: Thin, Hairline, Extra Light, Ultra Light, Light, Semilight, Regular, Medium, Semibold, Demibold, Bold, Extra Bold, Ultra Bold, Black, Heavy (регистр, дефис и пробел после Extra/Ultra/Semi/Demi не важны). Имя только из слов начертаний остаётся как есть.
  - Font Style: только прямые начертания выбранного семейства (курсив не показывается): по слову в имени шрифта, иначе по имени стиля перечисления (ENUMLOGFONTEX elfStyle), иначе по весу. Начертание шрифта со своим именем («Segoe UI Semibold») важнее такого же у самого семейства.
  - INI: вес — только число 100–900 (usWeightClass); имена (bold, semibold …) больше не читаются — ключ со словом получает вес по умолчанию. Таблица чисел — в комментарии FontLister.sample.ini; значения примера — числами (600, 400, 700).
  - Правило Semilight: у семейства с Semilight Light = 200, Semilight = 300; иначе Light = 300, Extra Light = 200 (fontstyle::Style::number).
  - Число вручную — ближайшее начертание семейства (правила CSS, config::nearest_weight). Имя со словом начертания («Segoe UI Light», любое число) — Segoe UI и Light, число не смотрится; начертания нет у семейства — ближайшее к числу этого слова.
  - Шрифта нет или имя с ошибкой — в списках значения по умолчанию цветом dim (settings_page::font_shown), заголовок рисуется шрифтом по умолчанию (fontlist::heading_font).
  - Выбор семейства: вес — число начертания, ближайшего к показанному; выбор начертания: face = семейство, weight = его число. В INI пишется «Segoe UI, 18, 200».
  - Список семейств и начертания запоминаются до конца работы TC (шрифт, установленный позже, появится после перезапуска TC).
  - Убраны gdi::style_font, weight_face, config::is_weight_family; Semibold окон Settings — fontlist::semibold_font.
  - Тесты names_as_family_and_style, styles_of_a_family, ini_fonts; heading_text_round_trip — числа, имена и числа вне 100–900 не принимаются.
- Списки Settings (`popup_menu::show_list`): своё окно, как меню ПКМ; не больше 20 строк, своя полоса прокрутки (перетаскивание бегунка, щелчок по дорожке — страница), колесо (3 строки), PgUp/PgDn, Home/End, поиск по первым буквам (в пределах секунды; та же буква — следующая строка). Выбранная строка — с галочкой, подсвечена и видна при открытии; список открывается вниз или вверх — где больше места. Так открываются все списки Settings (не только Font): вид один. Окно не создалось — меню Windows, как раньше.
- H1 на всех вкладках и список Faces: точка по середине между семейством и начертанием («Segoe UI · Regular», sfnt::join_title). Family и Style читаются как раньше. Full name экземпляра — без точки (это имя, не заголовок).
- Info → таблица name: свёрнутые строки («…» у левого края) — цветом boxed; развёрнутые — как все.
- Тени: панели языка и блока Coverage и панель глифа на Glyphs — тень меню (гаусс 5 px, сдвиг 8 px вниз, 11 % / 34 %; widgets::panel_shadow), может лежать на панели инструментов, не на панели вкладок. Окна Settings и About — своё окно тени (слоистое, пропускает мышь, принадлежит окну панели — всегда над ним и рисуется только вокруг, исчезает вместе с ним; widgets::window_shadow); CS_DROPSHADOW убран — тень больше не пропадает при щелчке по вкладке окна плагина. Тень следует за окном (WM_WINDOWPOSCHANGED) и за темой.
- Анимация: окна Settings и About поднимаются на 16 px на своё место и проявляются (180 мс), закрываясь — опускаются на 8 px и гаснут (140 мс), как панели (WS_EX_LAYERED на время анимации; AnimateWindow и WM_PRINTCLIENT убраны). Панель Coverage снова поднимается на 16 px; пока она едет, ниже линии панели инструментов её нет (панель инструментов запоминается до рисования панели и возвращается после), в конце — ровно на своём месте. Так же теперь панель глифа на Glyphs (раньше во время анимации она на 16 px заходила на панель инструментов).
- Glyphs: страница под открытой панелью глифа не рисуется (GlyphsView::paint_covered: фон и панель инструментов); пока панель открывается и закрывается — видна и гаснет.
- Settings: Default Glyph Zoom — шаг 1 % (5–6400), Default Tracking — шаг 1, Default Leading — шаг 1. Glyph Table: справа от Show <reserved> glyphs и Show <control> glyphs — скобка и «when "Not covered" is enabled» цветом dim.
- Ключи языка: Settings/WeightSemilight, Settings/GlyNotCoveredNote.
- Версия 0.8.6 (Cargo.toml, Cargo.lock).

Отступления от задания: своим списком открываются все списки Settings (вид один); список Interface Font — тоже семейства; «Franklin Gothic Demi» остаётся семейством («Demi» без второго слова — не начертание); старые имена веса в INI (semibold, bold) теперь не читаются — вес по умолчанию; у семейства только из курсивов нет прямых начертаний — значения по умолчанию dim; анимация окон Settings и About — 180/140 мс со сдвигом (было проявление 150 мс); шрифт, установленный при запущенном TC, появится после перезапуска TC.

Проверено: 103 теста; check x86_64/i686 без предупреждений; шаблон языка пересобран; программная отрисовка: список с полосой прокрутки (светлая, тёмная), меню ПКМ без изменений; Settings → Info и Specimen («Segoe UI Light», 900 → Segoe UI + Light; «Segoe IU» → значения по умолчанию dim; на заглушке шрифтов Segoe UI); панель Coverage открытая и на 30 % анимации, тень на панели инструментов; панель глифа (светлая и кадр анимации тёмной); Info — H1 с точкой, свёрнутые строки name. Не проверено: в TC на Windows — всё окно Windows: перечисление шрифтов (какие семейства и начертания покажет реальная система), списки (колесо, клавиши, буквы, перетаскивание), окна тени, анимация окон Settings и About, поведение при щелчке по вкладкам.

**02.01 — решения владельца по свойствам шрифта (для 0.8.7; код ещё не менялся).**

- Light = 300, Semilight = 350, без условия (правило «Light 200 при Semilight» отменено: оно расходилось с CSS и DirectWrite и давало Extra Light и Light одно число).
- В списке Font и в INI — полное имя семейства из таблицы `name`; внутри плагина — имя GDI (LOGFONT, не больше 31 знака), им и создаётся шрифт.
- Demi = 600 (usWeightClass; System.Windows.FontWeights.DemiBold). Book = 450 (шкала FontLab 8: News 450; Gentium Book, Joanna Nova, Majola). Book и Demi — в Font или в Font Style по таблице `name`: сначала поля 16–17, затем 1–2, затем общее правило. Остальные слова начертаний — сразу по общему правилу. Окончательный ответ по этому пункту — после ответа на вопрос, как плагин передаёт вес в GDI.
- Проверено на шрифтах Ubuntu: DejaVu Sans — поле 2 и 17 «Book», usWeightClass 400; URW Gothic Book — 400, URW Gothic Demi и URW Bookman Demi — 600 (поле 2 «Demi»).
- Extra Black = 950 (синоним Ultra Black), Hairline = 1 (отдельно от Thin = 100); INI — числа 1–950.
- Ширина (Condensed, SemiCondensed …) остаётся в имени семейства: Bahnschrift, Bahnschrift SemiCondensed, Bahnschrift Condensed — отдельные строки Font (как семейства WWS в DirectWrite). Поля Font Stretch нет.
- Цена чтения таблиц принята: таблицы `name` читаются один раз, в фоне, при первом открытии Settings, и хранятся в памяти до перезапуска TC. Шрифты без таблицы `name` (Type 1) — по имени GDI и общему правилу.

**02.01 — свойства шрифта по решениям владельца (сделано; номер версии не менялся — 0.8.6, новый номер — по слову владельца).**

Ответ владельца на вопрос о словах начертаний: «оба» — (а) порядок полей таблицы `name` (16–17, затем 1–2) для всех слов, не только Book и Demi; (б) общее правило берёт слова начертаний только с конца имени.

- Вес в GDI: как и раньше, GDI получает имя Windows и вес того шрифта начертания, которые дала Windows при перечислении (fontlist::heading_font), а не число INI. Число INI — только для выбора начертания. Шрифта нет ни из INI, ни по умолчанию — имя и число INI как есть (Windows подставит похожий).
- fontstyle: стили Hairline 1, Thin 100, Extra Light 200, Light 300, Semilight 350, Regular 400, Book 450, Medium 500, Semibold 600, Bold 700, Extra Bold 800, Black 900, Extra Black 950 (Style::number без условия). Слова: Hairline, Thin, Extra/Ultra Light, Light, Semi/Demi Light, Regular (Normal, Roman), Book, Medium, Semi/Demi Bold, Demi, Bold, Extra/Ultra Bold, Black, Heavy, Extra/Ultra Black; ширина: Ultra/Extra/Semi Condensed, Condensed, Semi/Extra/Ultra Expanded, Expanded, Narrow, Wide; курсив: Italic, Oblique.
- Шрифт с таблицей `name` (fontstyle::place): семейство — поле 16, иначе 1; начертание — слова поля 17, иначе 2; у переменного шрифта — имя его именованного экземпляра (fvar: по elfFullName, иначе по имени Windows до 31 знака и весу). Из слов начертания в Font Style идёт только вес; ширина и прочие слова (Text, Display …) — в Font: «Bahnschrift» + «SemiBold SemiCondensed» = Bahnschrift SemiCondensed, Semibold. Слова поля семейства остаются в семействе: «Arial Black» + «Regular» = Arial Black, Regular. Нет слова веса — по весу шрифта.
- Шрифт без таблицы (Type 1, растровый) и имя из INI — общее правило (fontstyle::split): слова начертаний только в конце имени, слово ширины среди них остаётся в семействе; «Black Ops One», «Black Han Sans» — целые семейства.
- INI (fontstyle::resolve): имя — семейство, число выбирает начертание; иначе семейство и слово в конце (слово главнее числа); иначе имя Windows («Bahnschrift SemiBold SemiConden»). Веса INI — числа 1–950 (config::parse_weight); таблица чисел и слов — в FontLister.sample.ini.
- Таблицы читаются GetFontData (`name`, `fvar`) один раз и хранятся до перезапуска TC: все шрифты — в фоне при первом открытии Settings (fontlist::read_all); заголовок до этого — только шрифты, имя которых начинается с первого слова его семейства; не нашлось — все шрифты сразу (один раз). Таблицы разбирает read-fonts, как в Info (минимальный sfnt из двух таблиц).
- Ключи языка: WeightHairline, WeightBook, WeightExtraBlack.
- Тесты: names_as_family_and_style, fonts_by_their_tables, instances_of_a_variable_font, tables_of_a_font_file (Ubuntu Sans Mono[wght] и DejaVu Sans этой машины), styles_of_a_family, ini_fonts; heading_text_round_trip — числа 1–950.

Проверено: 106 тестов; check x86_64/i686 без предупреждений; шаблон языка пересобран; отрисовка Settings → Info на заглушке шрифтов: Bahnschrift SemiCondensed 600 → Semibold, DejaVu Sans 400 → Book, Segoe UI 350 → Semilight. Не проверено: на Windows — чтение таблиц GetFontData, какие семейства покажут реальные шрифты (Franklin Gothic, Bahnschrift, Sitka, Segoe UI Variable), время чтения при многих шрифтах. Длинное имя семейства в поле Font обрезается «…» (ширина поля прежняя).
