//! What the Info tab shows: a title and sections of fields and grids.
//! Built by `info.rs` (sfnt fonts) and `legacy.rs` (Type 1, FON, FNT);
//! drawn by the Info page; copied as plain text.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// One line of text (long text wraps).
    Text,
    /// Several lines: shown as a framed box.
    Multi,
    /// A web address: shown as a link.
    Url,
    /// Lines "index<Tab>value<Tab>text" shown as blocks side by side (PANOSE);
    /// a line that starts with WARN is a warning below them.
    Tiles,
    /// Lines shown in columns side by side, at least this many lines in a
    /// column (OpenType Features, named sets): "text", or "<Tab>1.<Tab>text"
    /// (a number right-aligned before the text).
    Columns(u8),
    /// A problem found by a check: the value after a warning sign.
    Warning,
    /// Checks passed: the value after a green tick.
    Passed,
}

/// Sections the tool bar of the Info tab shows and hides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SecKind {
    #[default]
    Plain,
    Checks,
    TechSpecs,
}

/// Start of a warning line.
pub const WARN: char = '\u{26A0}';

#[derive(Clone, Debug)]
pub struct Field {
    pub label: String,
    pub value: String,
    pub kind: FieldKind,
}

#[derive(Clone, Debug, Default)]
pub struct Grid {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Row ranges that fold into one row (name table: font-specific names).
    pub groups: Vec<std::ops::Range<usize>>,
    /// Long grid of short rows: shown in several parts side by side (Tables).
    pub split: bool,
}

#[derive(Clone, Debug)]
pub enum Item {
    Field(Field),
    /// A subsection heading (H3). `tag`: table tag shown as code ("name"),
    /// `text`: its description ("Naming table").
    Heading { tag: Option<String>, text: String },
    Grid(Grid),
    /// A remark in grey (for example "table is damaged").
    Note(String),
}

#[derive(Clone, Debug)]
pub struct Section {
    pub title: String,
    pub items: Vec<Item>,
    pub kind: SecKind,
}

#[derive(Clone, Debug, Default)]
pub struct InfoDoc {
    pub title: String,
    pub sections: Vec<Section>,
}

impl FieldKind {
    /// Shown in columns: the least number of lines in a column.
    pub fn min_lines(self) -> Option<usize> {
        match self {
            FieldKind::Tiles => Some(3),
            FieldKind::Columns(n) => Some(n.max(1) as usize),
            _ => None,
        }
    }
}

impl Section {
    pub fn new(title: impl Into<String>) -> Section {
        Section { title: title.into(), items: Vec::new(), kind: SecKind::Plain }
    }

    pub fn of_kind(title: impl Into<String>, kind: SecKind) -> Section {
        Section { kind, ..Section::new(title) }
    }

    /// A field of a given kind as it is (Checks).
    pub fn push(&mut self, label: impl Into<String>, value: impl Into<String>, kind: FieldKind) {
        self.items.push(Item::Field(Field { label: label.into(), value: value.into(), kind }));
    }

    /// Add a field; empty values are skipped. A value with line breaks
    /// becomes a multi-line field, a value that starts with http(s):// a link.
    pub fn field(&mut self, label: impl Into<String>, value: impl Into<String>) {
        let value = normalize(&value.into());
        if value.is_empty() {
            return;
        }
        let kind = if value.contains('\n') {
            FieldKind::Multi
        } else if is_url(&value) {
            FieldKind::Url
        } else {
            FieldKind::Text
        };
        self.items.push(Item::Field(Field { label: label.into(), value, kind }));
    }

    /// Lines in columns, at least `min` lines in a column.
    pub fn columns(&mut self, label: impl Into<String>, lines: &[String], min: u8) {
        if !lines.is_empty() {
            self.items.push(Item::Field(Field { label: label.into(), value: lines.join("\n"), kind: FieldKind::Columns(min) }));
        }
    }

    pub fn tiles(&mut self, label: impl Into<String>, lines: &[String]) {
        if !lines.is_empty() {
            self.items.push(Item::Field(Field { label: label.into(), value: lines.join("\n"), kind: FieldKind::Tiles }));
        }
    }

    /// Subsection without a table tag ("Tables").
    pub fn heading(&mut self, text: impl Into<String>) {
        self.items.push(Item::Heading { tag: None, text: text.into() });
    }

    /// Subsection of a table: `tag` as code, then the description.
    pub fn table_heading(&mut self, tag: &str, text: &str) {
        self.items.push(Item::Heading { tag: Some(tag.trim_end().to_string()), text: text.to_string() });
    }

    pub fn note(&mut self, text: impl Into<String>) {
        self.items.push(Item::Note(text.into()));
    }

    pub fn grid(&mut self, columns: &[&str], rows: Vec<Vec<String>>) {
        if rows.is_empty() {
            return;
        }
        let columns = columns.iter().map(|c| c.to_string()).collect();
        self.items.push(Item::Grid(Grid { columns, rows, groups: Vec::new(), split: false }));
    }

    /// Fields after a heading become one Property / Value grid (Tech Specs
    /// shows every table as a grid).
    pub fn fields_to_grids(&mut self) {
        let mut out: Vec<Item> = Vec::new();
        let mut rows: Vec<Vec<String>> = Vec::new();
        let flush = |out: &mut Vec<Item>, rows: &mut Vec<Vec<String>>| {
            if !rows.is_empty() {
                let columns = vec!["Property".to_string(), "Value".to_string()];
                out.push(Item::Grid(Grid { columns, rows: std::mem::take(rows), groups: Vec::new(), split: false }));
            }
        };
        for it in std::mem::take(&mut self.items) {
            match it {
                Item::Field(f) => rows.push(vec![f.label, f.value]),
                other => {
                    flush(&mut out, &mut rows);
                    out.push(other);
                }
            }
        }
        flush(&mut out, &mut rows);
        self.items = out;
    }

    /// Text of the subsection that contains item `at`: from its heading to
    /// the next heading.
    pub fn subsection_text(&self, at: usize) -> String {
        if self.items.is_empty() {
            return String::new();
        }
        let at = at.min(self.items.len() - 1);
        let start = self.items[..=at].iter().rposition(|i| matches!(i, Item::Heading { .. })).unwrap_or(0);
        let end = self.items[start + 1..]
            .iter()
            .position(|i| matches!(i, Item::Heading { .. }))
            .map(|p| start + 1 + p)
            .unwrap_or(self.items.len());
        let out: String = self.items[start..end].iter().map(item_text).collect();
        out.trim_start_matches('\n').to_string()
    }
}

/// Line breaks to \n, trailing spaces and empty lines at both ends removed,
/// NUL characters removed.
pub fn normalize(s: &str) -> String {
    let s = s.replace("\r\n", "\n").replace('\r', "\n").replace('\0', "");
    let lines: Vec<&str> = s.split('\n').map(str::trim_end).collect();
    let first = lines.iter().position(|l| !l.trim().is_empty());
    let last = lines.iter().rposition(|l| !l.trim().is_empty());
    match (first, last) {
        (Some(a), Some(b)) => lines[a..=b].join("\n").trim().to_string(),
        _ => String::new(),
    }
}

pub fn is_url(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    (l.starts_with("http://") || l.starts_with("https://")) && !s.contains(char::is_whitespace)
}

impl InfoDoc {
    /// The whole document as text: for Ctrl+C and "Copy all".
    pub fn to_text(&self) -> String {
        self.text_of(|_| true)
    }

    /// The document as text with the sections `shown` lets through.
    pub fn text_of(&self, shown: impl Fn(SecKind) -> bool) -> String {
        let mut out = String::new();
        out.push_str(&self.title);
        out.push('\n');
        for s in self.sections.iter().filter(|s| shown(s.kind)) {
            out.push('\n');
            out.push_str(&s.title);
            out.push('\n');
            out.push_str(&"=".repeat(s.title.chars().count()));
            out.push('\n');
            for item in &s.items {
                out.push_str(&item_text(item));
            }
        }
        out
    }
}

/// Heading as text: "name · Naming table".
pub fn heading_text(tag: &Option<String>, text: &str) -> String {
    match tag {
        Some(t) => format!("{t} · {text}"),
        None => text.to_string(),
    }
}

pub fn item_text(item: &Item) -> String {
    match item {
        Item::Field(f) => field_text(f),
        Item::Heading { tag, text } => format!("\n{}\n", heading_text(tag, text)),
        Item::Note(n) => format!("{n}\n"),
        Item::Grid(g) => grid_text(g),
    }
}

pub fn field_text(f: &Field) -> String {
    if f.label.is_empty() {
        format!("{}\n", f.value)
    } else if let FieldKind::Columns(_) = f.kind {
        let lines: Vec<String> = f.value.lines().map(|l| l.split('\t').filter(|c| !c.is_empty()).collect::<Vec<_>>().join(" ")).collect();
        format!("{}:\n{}\n", f.label, lines.join("\n"))
    } else if matches!(f.kind, FieldKind::Multi | FieldKind::Tiles) {
        format!("{}:\n{}\n", f.label, f.value)
    } else {
        format!("{}: {}\n", f.label, f.value)
    }
}

/// A grid as tab-separated lines (pastes into a spreadsheet).
pub fn grid_text(g: &Grid) -> String {
    let mut out = g.columns.join("\t");
    out.push('\n');
    for r in &g.rows {
        let cells: Vec<String> = r.iter().map(|c| c.replace('\n', " ")).collect();
        out.push_str(&cells.join("\t"));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_kinds() {
        let mut s = Section::new("General");
        s.field("A", "  ");
        s.field("B", "one\r\ntwo\r\n");
        s.field("C", "https://example.com/x");
        s.field("D", "plain");
        assert_eq!(s.items.len(), 3);
        let kinds: Vec<FieldKind> = s
            .items
            .iter()
            .map(|i| match i {
                Item::Field(f) => f.kind,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(kinds, [FieldKind::Multi, FieldKind::Url, FieldKind::Text]);
        let doc = InfoDoc { title: "T".into(), sections: vec![s] };
        assert!(doc.to_text().contains("B:\none\ntwo\n"));
    }
}
