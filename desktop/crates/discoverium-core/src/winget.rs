//! Reading winget's table output (`winget list`, `winget upgrade`,
//! `winget pin list`). Nothing here runs winget; the parsers are tested on
//! sample text.

/// One row of a winget table.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Row {
    pub name: String,
    pub id: String,
    pub version: String,
    /// The newer version `upgrade` offers ("" when none).
    pub available: String,
    pub source: String,
    /// `pin list`: Pinning, Blocking or Gating ("" elsewhere).
    pub pin: String,
}

/// Parses a winget table. Columns are found from the header line (the one
/// above the line of dashes), by character position, so names with
/// non-ASCII letters line up. Progress spinners before the header and
/// summary lines after the rows ("2 upgrades available.") are skipped.
pub fn parse_table(text: &str) -> Vec<Row> {
    let lines: Vec<&str> = text.lines().map(|l| l.rsplit('\r').next().unwrap_or(l)).collect();
    let Some(dash) = lines.iter().position(|l| l.trim().len() > 3 && l.trim().chars().all(|c| c == '-')) else {
        return Vec::new();
    };
    let Some(header) = dash.checked_sub(1).map(|i| lines[i]) else { return Vec::new() };
    let header: Vec<char> = header.chars().collect();
    // Column starts: a non-space after a space (or the line's start).
    let mut cols: Vec<(usize, String)> = Vec::new();
    let mut i = 0;
    while i < header.len() {
        if header[i] != ' ' && (i == 0 || header[i - 1] == ' ') {
            let start = i;
            while i < header.len() && header[i] != ' ' {
                i += 1;
            }
            cols.push((start, header[start..i].iter().collect::<String>().to_lowercase()));
        } else {
            i += 1;
        }
    }
    // "Pin type" is one column of two words.
    if let Some(p) = cols.iter().position(|(_, c)| c == "pin") {
        if cols.get(p + 1).is_some_and(|(_, c)| c == "type") {
            cols.remove(p + 1);
            cols[p].1 = "pin type".into();
        }
    }
    // Header words are localized; fall back to the column's position.
    let slot = |name: &str, n: usize| cols.iter().position(|(_, c)| c == name).or((n < cols.len()).then_some(n));
    let name_c = slot("name", 0);
    let id_c = slot("id", 1);
    let version_c = slot("version", 2);
    let available_c = cols.iter().position(|(_, c)| c == "available");
    let source_c = cols.iter().position(|(_, c)| c == "source");
    let pin_c = cols.iter().position(|(_, c)| c == "pin" || c == "pin type");
    let mut out = Vec::new();
    for line in &lines[dash + 1..] {
        let chars: Vec<char> = line.chars().collect();
        if chars.iter().all(|c| c.is_whitespace()) {
            continue;
        }
        let cell = |c: Option<usize>| -> String {
            let Some(c) = c else { return String::new() };
            let start = cols[c].0.min(chars.len());
            let end = cols.get(c + 1).map_or(chars.len(), |n| n.0.min(chars.len()));
            chars[start..end].iter().collect::<String>().trim().to_string()
        };
        let row = Row {
            name: cell(name_c),
            id: cell(id_c),
            version: cell(version_c),
            available: cell(available_c),
            source: cell(source_c),
            pin: cell(pin_c),
        };
        // A summary line has text only in the first column.
        if row.id.is_empty() || row.id.contains(' ') {
            continue;
        }
        out.push(row);
    }
    out
}

/// Lower-case, letters and digits only, for matching names.
fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The winget row for an installed program: same ID first, else same name.
/// A name winget cut short ("Microsoft Visual C++ 2015…") matches by prefix.
pub fn row_for<'a>(rows: &'a [Row], name: &str, winget_id: Option<&str>) -> Option<&'a Row> {
    if let Some(id) = winget_id {
        if let Some(r) = rows.iter().find(|r| r.id.eq_ignore_ascii_case(id)) {
            return Some(r);
        }
    }
    let n = squash(name);
    rows.iter().find(|r| squash(&r.name) == n).or_else(|| {
        rows.iter().find(|r| r.name.ends_with('…') && {
            let p = squash(r.name.trim_end_matches('…'));
            p.len() >= 8 && n.starts_with(&p)
        })
    })
}

/// IDs winget will not upgrade: anything pinned (`winget pin list`).
pub fn pinned_ids(pin_list: &str) -> Vec<String> {
    parse_table(pin_list).into_iter().map(|r| r.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const UPGRADE: &str = "   - \r   \\ \rName                         Id                     Version     Available   Source\n------------------------------------------------------------------------------------------\nMicrosoft Visual C++ 2015-2… Microsoft.VCRedist.2015 14.38.33130 14.40.33810 winget\nNotepad++                    Notepad++.Notepad++    8.6.2       8.7.1       winget\nÄpfel Büro                   Apfel.Buero            1.0         1.1         winget\n3 upgrades available.\n";

    #[test]
    fn reads_upgrade_table() {
        let rows = parse_table(UPGRADE);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1], Row { name: "Notepad++".into(), id: "Notepad++.Notepad++".into(), version: "8.6.2".into(), available: "8.7.1".into(), source: "winget".into(), pin: String::new() });
        assert_eq!(rows[2].id, "Apfel.Buero", "non-ASCII names keep the columns aligned");
    }

    #[test]
    fn matches_programs_by_id_then_name() {
        let rows = parse_table(UPGRADE);
        assert_eq!(row_for(&rows, "whatever", Some("notepad++.notepad++")).unwrap().version, "8.6.2");
        assert_eq!(row_for(&rows, "Notepad ++", None).unwrap().id, "Notepad++.Notepad++");
        assert_eq!(row_for(&rows, "Microsoft Visual C++ 2015-2022 Redistributable (x64)", None).unwrap().id, "Microsoft.VCRedist.2015");
        assert!(row_for(&rows, "Paint", None).is_none());
    }

    #[test]
    fn reads_pins_and_empty_output() {
        let pins = "Name      Id                  Version Source Pin type\n----------------------------------------------------\nPowerToys Microsoft.PowerToys 0.86    winget Pinning\n";
        assert_eq!(pinned_ids(pins), ["Microsoft.PowerToys"]);
        assert!(parse_table("No installed package found matching input criteria.").is_empty());
    }
}
