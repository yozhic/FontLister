//! Interface translations: langs\<code>.lng next to the plugin, selected with
//! [General] Language=<code> (three letters, e.g. rus). English is built in.
//!
//! File format (UTF-8, BOM allowed): `Key=Text` per line, `;` starts a comment,
//! `[Section]` lines are allowed and ignored. An empty or missing text falls
//! back to English. `%1`, `%2` are replaced with values; `\n` is a line break.
//! Platform independent, covered by tests.

use std::collections::HashMap;
use std::sync::RwLock;

/// (group, key, English text). The order is the order in the .lng files.
pub const STRINGS: &[(&str, &str, &str)] = &[
    ("Tabs", "TabSpecimen", "Specimen"),
    ("Tabs", "TabCoverage", "Coverage"),
    ("Tabs", "TabGlyphs", "Glyphs"),
    ("Tabs", "TabInfo", "Info"),
    ("Tabs", "TabTypetester", "Typetester"),
    ("Tabs", "MenuSettings", "Settings..."),
    ("Tabs", "MenuAbout", "About..."),
    ("Faces", "FaceOf", "Face %1/%2"),
    ("Info sections", "SecGeneral", "General"),
    ("Info sections", "SecCreator", "Creator"),
    ("Info sections", "SecLegal", "Legal"),
    ("Info sections", "SecDetails", "Details"),
    ("Info sections", "SecTechSpecs", "Tech Specs"),
    ("Info fields", "Family", "Family"),
    ("Info fields", "Style", "Style"),
    ("Info fields", "AxisValues", "Axis Values"),
    ("Info fields", "Version", "Version"),
    ("Info fields", "Glyphs", "Glyphs"),
    ("Info fields", "Faces", "Faces"),
    ("Info fields", "FullName", "Full name"),
    ("Info fields", "PostscriptName", "Postscript name"),
    ("Info fields", "UniqueId", "Unique ID"),
    ("Info fields", "CreationDate", "Creation date"),
    ("Info fields", "ModificationDate", "Modification date"),
    ("Info fields", "Description", "Description"),
    ("Info fields", "Designer", "Designer"),
    ("Info fields", "Manufacturer", "Manufacturer"),
    ("Info fields", "Vendor", "Vendor"),
    ("Info fields", "DesignerUrl", "Designer URL"),
    ("Info fields", "VendorUrl", "Vendor URL"),
    ("Info fields", "Copyright", "Copyright"),
    ("Info fields", "Trademark", "Trademark"),
    ("Info fields", "LicenseUrl", "License URL"),
    ("Info fields", "License", "License"),
    ("Info fields", "Embedding", "Embedding"),
    ("Info fields", "Format", "Format"),
    ("Info fields", "Technologies", "Technologies"),
    ("Info fields", "OpticalSize", "Optical Size"),
    ("Info fields", "DesignLanguages", "Design Languages"),
    ("Info fields", "Languages", "Supported Languages"),
    ("Info fields", "Features", "OpenType Features"),
    ("Info fields", "CharacterVariants", "Character Variants"),
    ("Info fields", "StylisticSets", "Stylistic Sets"),
    ("Info fields", "Kerning", "Kerning"),
    ("Info fields", "Hinting", "Hinting"),
    ("Info fields", "Panose", "PANOSE"),
    ("Info fields", "UnitsPerEm", "Units per eM"),
    ("Info fields", "Yes", "Yes"),
    ("Info fields", "No", "No"),
    ("Glyphs", "AllGlyphs", "All Glyphs: %1"),
    ("Glyphs", "CopySvg", "SVG code"),
    ("Glyphs", "SaveSvg", "SVG code to file..."),
    ("Glyphs", "SavePng", "Picture to file... (\u{2248} %1 px)"),
    ("Glyphs", "SvgFiles", "SVG image"),
    ("Glyphs", "PngFiles", "PNG image"),
    ("Glyphs", "SaveFailed", "The file is not saved: %1"),
    ("Glyphs", "NoPicture", "the glyph has no picture"),
    ("Glyphs", "OtherCodes", "Other code points: %1"),
    ("Glyphs", "Unencoded", "Unencoded glyphs: %1"),
    ("Glyphs", "ColrComponents", "COLR components: %1"),
    ("Glyphs", "UnicodeRanges", "Unicode Ranges"),
    ("Glyphs", "NotCoveredSwitch", "Not covered"),
    ("Glyphs", "CellSize", "Cell Size"),
    ("Glyphs", "ShowMetrics", "Metrics"),
    ("Glyphs", "RangesOff", "Unicode Ranges is off"),
    ("Glyphs", "TocFilter", "Filter"),
    ("Glyphs", "MetricAscender", "ascender"),
    ("Glyphs", "MetricCapHeight", "cap height"),
    ("Glyphs", "MetricXHeight", "x-height"),
    ("Glyphs", "MetricBaseline", "baseline"),
    ("Glyphs", "MetricDescender", "descender"),
    ("Coverage", "SourceHyperglot", "Hyperglot"),
    ("Coverage", "SourceUnicode", "Unicode"),
    ("Coverage", "SumUnicodeVersion", "Unicode Version:"),
    ("Coverage", "SumBlocksDb", "Blocks in DB:"),
    ("Coverage", "SumBlocksExcluded", "(w/o Private Use, Surrogates)"),
    ("Coverage", "SumCharsDb", "Characters in DB:"),
    ("Coverage", "SumCharsExcluded", "(w/o controls, Private Use, Surrogates)"),
    ("Coverage", "SumHeadDatabase", "Database"),
    ("Coverage", "SumHeadFont", "Font"),
    ("Coverage", "SumDbChars", "Database Characters:"),
    ("Coverage", "SumPuaChars", "Private Use Characters:"),
    ("Coverage", "SumOfFontChars", "(%1 of font chars)"),
    ("Coverage", "SumFullBlocks", "Fully Covered Blocks:"),
    ("Coverage", "SumPartBlocks", "Partially Covered Blocks:"),
    ("Coverage", "ColStart", "Start"),
    ("Coverage", "ColBlock", "Block"),
    ("Coverage", "ColSubblock", "Subblock"),
    ("Coverage", "ColChars", "Chars"),
    ("Coverage", "PanelRange", "Range:"),
    ("Coverage", "CoverageFilterUnicode", "Filter by block, subblock or code (U+0410)"),
    ("Coverage", "OpenBlockTip", "Open Block Panel"),
    ("Coverage", "SumLanguageData", "Language Data:"),
    ("Coverage", "SumCovered", "Covered by font:"),
    ("Coverage", "SumDatabase", "Database:"),
    ("Coverage", "SumLanguages", "languages"),
    ("Coverage", "SumFailedShaping", "%1 more languages have every character,\nbut fail the shaping checks (an orange S sign):\nthey are not counted as covered."),
    ("Coverage", "Include", "Include:"),
    ("Coverage", "IncHistorical", "Historical languages"),
    ("Coverage", "IncConstructed", "Constructed languages"),
    ("Coverage", "IncSecondary", "Secondary orthographies"),
    ("Coverage", "IncVerified", "Verified data"),
    ("Coverage", "IncPreliminary", "Preliminary data"),
    ("Coverage", "IncDraft", "Draft data"),
    ("Coverage", "ColScript", "Script"),
    ("Coverage", "ColCoverage", "Coverage"),
    ("Coverage", "ColLangs", "Langs"),
    ("Coverage", "ColLanguage", "Language"),
    ("Coverage", "ColSpeakers", "Speakers"),
    ("Coverage", "UnsupportedLangs", "Unsupported languages"),
    ("Coverage", "UnsupportedBlocks", "Unsupported blocks"),
    ("Coverage", "CharacterSets", "Character sets:"),
    ("Coverage", "SetsBase", "Base"),
    ("Coverage", "SetsAll", "All"),
    ("Coverage", "CoverageFilter", "Filter by script, language or ISO code"),
    ("Coverage", "NothingFound", "Nothing found."),
    ("Coverage", "NoUnicodeMap", "This font has no Unicode character map: its language coverage is unknown."),
    ("Coverage", "BarTip", "%1 of %2 characters:\n%3 of the script itself,\n%4 shared with other scripts\n(punctuation, digits, combining marks)"),
    ("Coverage", "ScriptBarTip", "The average of its %1 languages:\n%2% characters of the script itself,\n%3% shared with other scripts"),
    ("Coverage", "PanelScript", "Script:"),
    ("Coverage", "PanelAutonym", "Autonym:"),
    ("Coverage", "PanelSpeakers", "Speakers:"),
    ("Coverage", "PanelIso", "ISO 639-3:"),
    ("Coverage", "PanelOrthography", "Orthography:"),
    ("Coverage", "PanelValidity", "Data validity:"),
    ("Coverage", "PanelStatus", "Status:"),
    ("Coverage", "PanelContributors", "Contributors:"),
    ("Coverage", "PanelCoverage", "Coverage:"),
    ("Coverage", "PanelInSets", "In Sets:"),
    ("Coverage", "PanelShaping", "Shaping:"),
    ("Coverage", "NofMChars", "%1 of %2 characters"),
    ("Coverage", "CloseTip", "Close (Esc)"),
    ("Coverage", "OpenTip", "Open Language Panel"),
    ("Coverage", "OrthPrimary", "Primary"),
    ("Coverage", "OrthLocal", "Local"),
    ("Coverage", "OrthSecondary", "Secondary"),
    ("Coverage", "OrthHistorical", "Historical"),
    ("Coverage", "OrthTransliteration", "Transliteration"),
    ("Coverage", "StatusHistorical", "Historical language"),
    ("Coverage", "StatusConstructed", "Constructed language"),
    ("Coverage", "ValidityDraft", "Draft"),
    ("Coverage", "ValidityPreliminary", "Preliminary"),
    ("Coverage", "ValidityVerified", "Verified"),
    ("Coverage", "ValidityTip", "Data validity: %1"),
    ("Coverage", "ShapingPassed", "Passed"),
    ("Coverage", "ShapingFailed", "Failed"),
    ("Coverage", "ShapingUnchecked", "Not checked: characters are missing"),
    ("Coverage", "ShapingNoFont", "Not checked: the font is not OpenType"),
    ("Coverage", "ShapingTip", "Shaping: %1"),
    ("Coverage", "ShapingJoining", "joining forms"),
    ("Coverage", "ShapingMarks", "mark attachment"),
    ("Coverage", "ShapingConjuncts", "conjuncts"),
    ("Coverage", "ShapingHalfForms", "half forms"),
    ("Coverage", "ShapingNone", "no checks for this language"),
    ("Coverage", "GroupNote", "This language needs all its scripts together: %1."),
    ("Coverage", "SetBase", "Base set"),
    ("Coverage", "InSetBase", "Base"),
    ("Coverage", "SetMarks", "Marks"),
    ("Coverage", "SetAuxiliary", "Auxiliary"),
    ("Coverage", "SetPunctuation", "Punctuation"),
    ("Coverage", "SetNumerals", "Numerals"),
    ("Coverage", "SetCurrency", "Currency"),
    ("Coverage", "Requirements", "Design requirements"),
    ("Coverage", "Sources", "Sources"),
    ("Coverage", "Note", "Note"),
    ("Info sections", "SecChecks", "Checks"),
    ("Checks", "InfoChecksSwitch", "Checks"),
    ("Checks", "InfoTechSwitch", "Tech Specs"),
    ("Checks", "ChecksPassed", "No problems found: all %1 checks passed."),
    ("Checks", "ChecksOthers", "The other %1 checks passed."),
    ("Checks", "CheckNotdef", ".notdef glyph"),
    ("Checks", "CheckClipping", "Clipping"),
    ("Checks", "CheckLineSpacing", "Line spacing"),
    ("Checks", "CheckMonospace", "Monospace"),
    ("Checks", "CheckPanose", "PANOSE"),
    ("Checks", "CheckHeights", "x-height, cap height"),
    ("Checks", "CheckSpaces", "Spaces"),
    ("Checks", "CheckUpm", "Units per em"),
    ("Checks", "CheckAvgWidth", "Average width"),
    ("Checks", "CheckMaxWidth", "Widest glyph"),
    ("Checks", "NotdefBlank", "Glyph 0 (.notdef) is blank: a character the font lacks shows as empty space instead of a box."),
    ("Checks", "NotdefNotFirst", "The .notdef glyph is glyph %1, not glyph 0: apps show glyph 0 for missing characters."),
    ("Checks", "NotdefCodePoint", "Glyph 0 (.notdef) has a code point, %1: it should have none."),
    ("Checks", "WinAscentLow", "OS/2 usWinAscent is %1, lower than the highest point of the glyphs (head yMax %2): Windows cuts off their tops."),
    ("Checks", "WinAscentHigh", "OS/2 usWinAscent is %1, more than double the highest point of the glyphs (head yMax %2): lines on Windows are too far apart."),
    ("Checks", "WinDescentLow", "OS/2 usWinDescent is %1, less than the depth of the lowest point of the glyphs (%2 below the baseline): Windows cuts off their bottoms."),
    ("Checks", "WinDescentHigh", "OS/2 usWinDescent is %1, more than double the depth of the lowest point of the glyphs (%2 below the baseline): lines on Windows are too far apart."),
    ("Checks", "MetricsDiffer", "OS/2 %1 is %2, but hhea %3 is %4: line spacing differs between Windows and macOS."),
    ("Checks", "MonoNotFixed", "The glyphs are all one width, but post.isFixedPitch is 0: apps do not treat the font as monospaced."),
    ("Checks", "MonoPanose", "The glyphs are all one width, but PANOSE %1 is %2, not %3 (Monospaced)."),
    ("Checks", "PropFixed", "post.isFixedPitch says the font is monospaced, but its glyphs have different widths."),
    ("Checks", "PropPanose", "PANOSE Proportion is 9 (Monospaced), but the glyphs have different widths."),
    ("Checks", "HeightDiffers", "OS/2 %1 is %2, but the letter %3 is %4 units high."),
    ("Checks", "SpacesDiffer", "The space is %1 units wide and the no-break space %2: they should be the same."),
    ("Checks", "UpmRange", "unitsPerEm is %1: it must be from 16 to 16384."),
    ("Checks", "UpmOdd", "unitsPerEm is %1: a power of 2 (or 1000, 2000) suits old renderers best."),
    ("Checks", "AvgWidth", "OS/2 xAvgCharWidth is %1, but the average width of the glyphs is %2: a sign of a problem in the font editor or compiler."),
    ("Checks", "MaxWidth", "hhea advanceWidthMax is %1, but the widest glyph is %2 units wide."),
    ("Specimen", "SecCharMap", "Character Map"),
    ("Specimen", "SecPangrams", "Pangrams"),
    ("Specimen", "SecCustom", "Custom Text"),
    ("Specimen", "NGlyphs", "%1 glyphs"),
    ("Specimen", "NFaces", "%1 faces"),
    ("Specimen", "VariableFont", "Variable"),
    ("Specimen", "SpecimenSize", "Specimen size"),
    ("Specimen", "CustomTextSize", "Custom Text size"),
    ("Specimen", "RowMenuTip", "Choose the pangram"),
    ("Specimen", "RowDeleteTip", "Delete the pangram"),
    ("Specimen", "RowAddTip", "Add a pangram"),
    ("Specimen", "RowMissing", "Line %1 is not in config\\%2"),
    ("Specimen", "CustomMenuTip", "Choose the text"),
    ("Specimen", "SizeOff", "Off"),
    ("Variable axes", "AxisWght", "Weight"),
    ("Variable axes", "AxisWdth", "Width"),
    ("Variable axes", "AxisOpsz", "Optical size"),
    ("Variable axes", "AxisSlnt", "Slant"),
    ("Variable axes", "AxisItal", "Italic"),
    ("Specimen", "ShowAxes", "Show Variable Axes"),
    ("Specimen", "HideAxes", "Hide Variable Axes"),
    ("Specimen", "CollapseBar", "Collapse Toolbar"),
    ("Specimen", "ExpandBar", "Expand Toolbar"),
    ("Typetester", "AlignLeft", "Align left"),
    ("Typetester", "AlignCenter", "Align center"),
    ("Typetester", "AlignRight", "Align right"),
    ("Typetester", "AlignJustify", "Justify"),
    ("Typetester", "TypetesterSize", "Size"),
    ("Typetester", "TypetesterLeading", "Leading, % of the size"),
    ("Typetester", "TypetesterTracking", "Tracking, 1/1000 em"),
    ("Typetester", "TypetesterIndent", "First Line Indent, em"),
    ("Typetester", "TypetesterSpaceAfter", "Space After, em"),
    ("Typetester", "TypetesterTextTip", "Choose the text"),
    ("Typetester", "ShowFeatures", "Show OpenType Features"),
    ("Typetester", "HideFeatures", "Hide OpenType Features"),
    ("Typetester", "ShowAxesFeatures", "Show Variable Axes and OpenType Features"),
    ("Typetester", "HideAxesFeatures", "Hide Variable Axes and OpenType Features"),
    ("Typetester", "AxesTitle", "Variable Axes"),
    ("Typetester", "TypetesterReset", "Reset to Defaults"),
    ("Typetester", "FeaturesTitle", "OpenType Features"),
    ("Typetester", "NoFeatures", "The font has no OpenType Features."),
    ("Typetester", "NoTexts", "No texts: config\\typetester.cfg is empty."),
    ("Settings", "GeneralTitle", "General"),
    ("Settings", "GenTheme", "Interface Theme"),
    ("Settings", "GenThemeTc", "Total Commander"),
    ("Settings", "GenThemeLight", "Light"),
    ("Settings", "GenThemeDark", "Dark"),
    ("Settings", "GenLanguage", "Language"),
    ("Settings", "GenLanguageBuiltIn", "English (built in)"),
    ("Settings", "GenNumberFormat", "Number Format"),
    ("Settings", "GenSystem", "System"),
    ("Settings", "GenLocaleHint", "en_US, ru_RU, etc."),
    ("Settings", "GenFont", "Interface Font"),
    ("Settings", "GenFontWindows", "Windows (%1)"),
    ("Settings", "GenDebugLog", "Diagnostic Log"),
    ("Settings", "UnitPt", "pt"),
    ("Settings", "UnitPx", "px"),
    ("Settings", "ThemeTitle", "Themes"),
    ("Settings", "ColScope", "Scope"),
    ("Settings", "ColLight", "Light"),
    ("Settings", "ColDark", "Dark"),
    ("Settings", "ColorBack", "Background"),
    ("Settings", "ColorText", "Text"),
    ("Settings", "ColorDim", "Secondary text"),
    ("Settings", "ColorLine", "Lines"),
    ("Settings", "ColorBar", "Panels"),
    ("Settings", "ColorHead", "Headers, plaques"),
    ("Settings", "ColorBoxed", "Blocks"),
    ("Settings", "ColorAccent", "Accent"),
    ("Settings", "ColorHover", "Hover"),
    ("Settings", "ColorFound", "Found"),
    ("Settings", "ColorWarn", "Warning"),
    ("Settings", "ColorOk", "Success"),
    ("Settings", "ColorCaution", "Caution"),
    ("Settings", "SpecimenTitle", "Specimen"),
    ("Settings", "SpecH1", "Headword 1"),
    ("Settings", "SpecSH", "Subheadword"),
    ("Settings", "SpecH2", "Headword 2"),
    ("Settings", "SpecFont", "Font"),
    ("Settings", "SpecColor", "Color"),
    ("Settings", "SpecMargins", "Margins"),
    ("Settings", "SpecTop", "Top"),
    ("Settings", "SpecBottom", "Bottom"),
    ("Settings", "SpecBackground", "Background"),
    ("Settings", "SpecBorder", "Border Bottom"),
    ("Settings", "SpecSize", "Default Specimen Text Size"),
    ("Settings", "SpecCustomSize", "Default Custom Text Size"),
    ("Settings", "SpecNotDef", ".notdef Glyph"),
    ("Settings", "NotDefFont", "Font"),
    ("Settings", "NotDefBox", "Box"),
    ("Settings", "WeightHairline", "Hairline"),
    ("Settings", "Weight100", "Thin"),
    ("Settings", "Weight200", "Extra Light"),
    ("Settings", "Weight300", "Light"),
    ("Settings", "WeightSemilight", "Semilight"),
    ("Settings", "Weight400", "Regular"),
    ("Settings", "WeightBook", "Book"),
    ("Settings", "Weight500", "Medium"),
    ("Settings", "Weight600", "Semibold"),
    ("Settings", "Weight700", "Bold"),
    ("Settings", "Weight800", "Extra Bold"),
    ("Settings", "Weight900", "Black"),
    ("Settings", "WeightExtraBlack", "Extra Black"),
    ("Settings", "VariantNormal", "Normal"),
    ("Settings", "VariantSmallCaps", "Small Caps"),
    ("Settings", "VariantAllSmallCaps", "All Small Caps"),
    ("Settings", "UnitPercent", "%"),
    ("Settings", "UnitEm", "em"),
    ("Settings", "UnitMilliEm", "1/1000 em"),
    ("Settings", "SpecH3", "Headword 3"),
    ("Settings", "CoverageTitle", "Coverage"),
    ("Settings", "CovUnicode", "Unicode"),
    ("Settings", "CovBlockWidth", "Block Column Width"),
    ("Settings", "CovSubWidth", "Subblock Column Width"),
    ("Settings", "CovBars", "Coverage bars"),
    ("Settings", "CovBaseSet", "Base Set"),
    ("Settings", "CovAllSets", "All Sets"),
    ("Settings", "GlyphsTitle", "Glyphs"),
    ("Settings", "GlyTable", "Glyph Table"),
    ("Settings", "GlyReserved", "Show <reserved> glyphs"),
    ("Settings", "GlyControls", "Show <control> glyphs"),
    ("Settings", "GlyAlways", "Always Show <controls>"),
    ("Settings", "GlyNotCoveredNote", "when \"Not covered\" is enabled"),
    ("Settings", "GlyAlwaysHint", "0009, 000A, 000D, 001C-001F, etc."),
    ("Settings", "GlyLabel", "Label All Glyphs"),
    ("Settings", "GlyShow", "Show"),
    ("Settings", "GlyText", "Text"),
    ("Settings", "GlyTextNote", "%N = number of glyphs."),
    ("Settings", "GlyPanel", "Glyph Panel"),
    ("Settings", "GlyFill", "Outline Fill"),
    ("Settings", "GlyZoom", "Default Glyph Zoom"),
    ("Settings", "GlyHand", "Hand Cursor"),
    ("Settings", "GlyGrab", "Hand Grabbing Cursor"),
    ("Settings", "GlyCursorsNote", "[cursors] folder."),
    ("Settings", "GlyExport", "Glyph Export"),
    ("Settings", "GlyPicture", "Picture Size"),
    ("Settings", "InfoTitle", "Info"),
    ("Settings", "InfoFold", "Fold Lines"),
    ("Settings", "InfoTables", "Tables Layout"),
    ("Settings", "TablesDefault", "Default"),
    ("Settings", "TablesCompact", "Compact"),
    ("Settings", "TablesDense", "Dense"),
    ("Settings", "TablesHeight", "Height"),
    ("Settings", "TypetesterTitle", "Typetester"),
    ("Settings", "TtChars", "Characters"),
    ("Settings", "TtSize", "Default Size"),
    ("Settings", "TtTracking", "Default Tracking"),
    ("Settings", "TtParas", "Paragraphs"),
    ("Settings", "TtAlign", "Default Align"),
    ("Settings", "TtLeading", "Default Leading"),
    ("Settings", "TtIndent", "Default Indent"),
    ("Settings", "TtSpace", "Default Space After"),
    ("Settings", "TtAlignLeft", "Left"),
    ("Settings", "TtAlignCenter", "Center"),
    ("Settings", "TtAlignRight", "Right"),
    ("Settings", "TtAlignJustify", "Justify"),
    ("Outline", "OutlineNoGlyph", "The font has no glyph for this character."),
    ("Outline", "OutlineBitmap", "This glyph has no outline (a bitmap font or a bitmap glyph)."),
    ("Outline", "UnitsPerEmValue", "Units Per eM: %1"),
    ("Outline", "ZoomValue", "Zoom: %1%"),
    ("Outline", "ShowNodes", "Nodes"),
    ("Outline", "FillSwitch", "Fill"),
    ("Outline", "ZoomInTip", "Zoom in (Ctrl+plus)"),
    ("Outline", "ZoomOutTip", "Zoom out (Ctrl+minus)"),
    ("Outline", "ZoomResetTip", "Default zoom (Ctrl+0)"),
    ("Outline", "HandTip", "Hand: move the drawing with the mouse (or hold Space)"),
    ("Outline", "PrevGlyphTip", "Previous glyph (Left)"),
    ("Outline", "NextGlyphTip", "Next glyph (Right)"),
    ("Outline", "DimLsb", "LSB"),
    ("Outline", "DimBounds", "box"),
    ("Outline", "DimRsb", "RSB"),
    ("Outline", "DimAdvance", "advance"),
    ("Context menu", "CopyValue", "Copy Value"),
    ("Context menu", "CopyRow", "Copy Row"),
    ("Context menu", "CopySection", "Copy Section"),
    ("Context menu", "CopySubsection", "Copy Subsection"),
    ("Context menu", "CopyAll", "Copy All"),
    ("Context menu", "OpenLink", "Open Link"),
    ("Messages", "NotReady", "This tab is not ready yet."),
    ("Messages", "NothingToSearch", "Nothing to search on this tab."),
    ("Specimen", "Apply", "Apply"),
    ("Specimen", "Cancel", "Cancel"),
    ("Messages", "ErrLoad", "Unable to read the font: %1"),
    ("About", "AboutText", "FontLister %1\nA Lister plugin for Total Commander to view font files.\n\nFont tables: read-fonts (Google Fontations). WOFF and WOFF2: wuff. Type 1, FON, FNT: FreeType. OpenType-SVG, COLR v1: resvg. EOT: eot-parse. Shaping: harfrust. Character names and blocks: Unicode 18.0. Language names: IANA Language Subtag Registry. Language coverage: Hyperglot (Rosetta Type). Checks: after fontspector."),
];

/// Parse a .lng file: Key=Text lines.
pub fn parse(text: &str) -> HashMap<String, String> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim().replace("\\n", "\n");
            if !v.is_empty() {
                map.insert(k.trim().to_string(), v);
            }
        }
    }
    map
}

/// A valid language code: three ASCII letters. "eng" means built-in English.
pub fn valid_code(code: &str) -> Option<String> {
    let c = code.trim().to_ascii_lowercase();
    (c.len() == 3 && c.chars().all(|ch| ch.is_ascii_lowercase())).then_some(c)
}

static CURRENT: RwLock<Option<HashMap<String, String>>> = RwLock::new(None);

/// Use these translations (None = English).
pub fn set(map: Option<HashMap<String, String>>) {
    if let Ok(mut g) = CURRENT.write() {
        *g = map;
    }
}

fn english(key: &str) -> &'static str {
    STRINGS.iter().find(|(_, k, _)| *k == key).map(|(_, _, t)| *t).unwrap_or("?")
}

fn lookup(map: Option<&HashMap<String, String>>, key: &str) -> String {
    map.and_then(|m| m.get(key).cloned()).unwrap_or_else(|| english(key).to_string())
}

/// Text for `key` in the current language.
pub fn tr(key: &str) -> String {
    let g = CURRENT.read().ok();
    lookup(g.as_ref().and_then(|g| g.as_ref()), key)
}

/// Text for `key` with %1, %2, … replaced by `args`.
pub fn trf(key: &str, args: &[&str]) -> String {
    let mut s = tr(key);
    for (i, a) in args.iter().enumerate().rev() {
        s = s.replace(&format!("%{}", i + 1), a);
    }
    s
}

/// A menu text as a window title: without the "..." (or "…") that marks
/// a command opening a window.
pub fn title(text: &str) -> String {
    let t = text.replace("...", "").replace('\u{2026}', "");
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Contents of a .lng file: every key with its English text as a comment;
/// `with_english` = the English text as the value (template), else empty.
#[cfg(test)]
pub fn make_file(header: &str, with_english: bool) -> String {
    let mut out = String::from(header);
    let mut group = "";
    for (g, k, t) in STRINGS {
        if *g != group {
            out.push_str(&format!("\n; --- {g} ---\n"));
            group = g;
        }
        let t = t.replace('\n', "\\n");
        out.push_str(&format!("; {t}\n{k}={}\n", if with_english { t.as_str() } else { "" }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_without_dots() {
        assert_eq!(title("Settings..."), "Settings");
        assert_eq!(title("Настройки\u{2026}"), "Настройки");
        assert_eq!(title("Picture to file... (\u{2248} 512 px)"), "Picture to file (\u{2248} 512 px)");
        assert_eq!(title("About"), "About");
    }

    #[test]
    fn parse_and_fallback() {
        let m = parse("\u{FEFF}; comment\n[Strings]\nFamily = Семейство\nStyle=\nFaceOf=Начертание %1 из %2\nBad line\n");
        assert_eq!(lookup(Some(&m), "Family"), "Семейство");
        // Empty value and missing key: English.
        assert_eq!(lookup(Some(&m), "Style"), "Style");
        assert_eq!(lookup(Some(&m), "Version"), "Version");
        assert_eq!(lookup(None, "Version"), "Version");
        assert_eq!(m.get("FaceOf").unwrap(), "Начертание %1 из %2");
    }

    #[test]
    fn codes() {
        assert_eq!(valid_code("RUS"), Some("rus".into()));
        assert_eq!(valid_code("ru"), None);
        assert_eq!(valid_code("../x"), None);
        assert_eq!(valid_code("r1s"), None);
    }

    #[test]
    fn keys_unique() {
        let mut keys: Vec<&str> = STRINGS.iter().map(|s| s.1).collect();
        keys.sort();
        let n = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), n, "duplicate keys");
    }

    /// The shipped .lng files contain exactly the plugin's keys.
    #[test]
    fn shipped_files_in_sync() {
        for (name, text) in [("template.lng", include_str!("../langs/template.lng"))] {
            let mut file_keys: Vec<String> = text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with(';') && !l.starts_with('[') && !l.starts_with('\u{FEFF}'))
                .filter_map(|l| l.split_once('=').map(|(k, _)| k.trim().to_string()))
                .collect();
            file_keys.sort();
            let mut keys: Vec<String> = STRINGS.iter().map(|s| s.1.to_string()).collect();
            keys.sort();
            assert_eq!(file_keys, keys, "{name}");
        }
        // The template's values are the English texts.
        let t = parse(include_str!("../langs/template.lng"));
        for (_, k, e) in STRINGS {
            assert_eq!(t.get(*k).map(String::as_str), Some(*e), "{k}");
        }
    }

    /// Writes langs/template.lng.
    /// Run: cargo test write_lang_files -- --ignored
    #[test]
    #[ignore]
    fn write_lang_files() {
        let head = "\u{FEFF}; FontLister interface language file (UTF-8).\n\
                    ; Use: copy this file to langs\\<code>.lng (three letters, e.g. deu.lng),\n\
                    ; write the translations after \"=\" and set [General] Language=<code>\n\
                    ; in FontLister.ini. Lines starting with \";\" are comments.\n\
                    ; An empty or missing text uses the built-in English.\n\
                    ; %1, %2 = values inserted by the plugin. \\n = line break.\n\
                    ;\n; Language: English\n; Author:\n";
        let crlf = |s: String| s.replace('\n', "\r\n");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("langs");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("template.lng"), crlf(make_file(head, true))).unwrap();
    }
}
