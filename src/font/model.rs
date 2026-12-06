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
}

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
}

#[derive(Clone, Debug)]
pub enum Item {
    Field(Field),
    /// A heading inside a section (Tech Specs: one per table).
    Heading(String),
    Grid(Grid),
    /// A remark in grey (for example "table is damaged").
    Note(String),
}

#[derive(Clone, Debug)]
pub struct Section {
    pub title: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Default)]
pub struct InfoDoc {
    pub title: String,
    pub sections: Vec<Section>,
}

impl Section {
    pub fn new(title: impl Into<String>) -> Section {
        Section { title: title.into(), items: Vec::new() }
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

    pub fn heading(&mut self, text: impl Into<String>) {
        self.items.push(Item::Heading(text.into()));
    }

    pub fn note(&mut self, text: impl Into<String>) {
        self.items.push(Item::Note(text.into()));
    }

    pub fn grid(&mut self, columns: &[&str], rows: Vec<Vec<String>>) {
        if rows.is_empty() {
            return;
        }
        let columns = columns.iter().map(|c| c.to_string()).collect();
        self.items.push(Item::Grid(Grid { columns, rows }));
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
        let mut out = String::new();
        out.push_str(&self.title);
        out.push('\n');
        for s in &self.sections {
            out.push('\n');
            out.push_str(&s.title);
            out.push('\n');
            out.push_str(&"=".repeat(s.title.chars().count()));
            out.push('\n');
            for item in &s.items {
                match item {
                    Item::Field(f) => out.push_str(&field_text(f)),
                    Item::Heading(h) => {
                        out.push('\n');
                        out.push_str(h);
                        out.push('\n');
                    }
                    Item::Note(n) => {
                        out.push_str(n);
                        out.push('\n');
                    }
                    Item::Grid(g) => out.push_str(&grid_text(g)),
                }
            }
        }
        out
    }
}

pub fn field_text(f: &Field) -> String {
    if f.kind == FieldKind::Multi {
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
