//! Section-level access to ini files that leaves every other byte untouched.

fn header_name(line: &str) -> Option<&str> {
    let t = line.trim_start_matches('\u{feff}').trim();
    t.strip_prefix('[')?.strip_suffix(']')
}

fn eol_of(line: &str) -> &str {
    if line.ends_with("\r\n") {
        "\r\n"
    } else if line.ends_with('\n') {
        "\n"
    } else {
        ""
    }
}

/// Returns (index of first body line, index one past the last body line) within `lines`.
fn section_range(lines: &[&str], section: &str) -> Option<(usize, usize)> {
    let h = lines.iter().position(|l| header_name(l) == Some(section))?;
    let end = lines[h + 1..].iter().position(|l| l.trim_start().starts_with('[') && header_name(l).is_some()).map_or(lines.len(), |p| h + 1 + p);
    Some((h + 1, end))
}

fn trim_eol(l: &str) -> &str {
    l.strip_suffix('\n').map(|s| s.strip_suffix('\r').unwrap_or(s)).unwrap_or(l)
}

/// Body lines of a section without line endings and without trailing blank lines.
pub fn extract_section(text: &str, section: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let (a, b) = section_range(&lines, section)?;
    let mut body: Vec<String> = lines[a..b].iter().map(|l| trim_eol(l).to_string()).collect();
    while body.last().is_some_and(|l| l.trim().is_empty()) {
        body.pop();
    }
    Some(body)
}

/// Replaces the body of a section; trailing blank lines of the old body and the file's
/// line-ending style are kept. Returns None when the section does not exist.
pub fn replace_section(text: &str, section: &str, new_body: &[String]) -> Option<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let (a, b) = section_range(&lines, section)?;
    let eol = match eol_of(lines[a - 1]) {
        "" => "\r\n",
        e => e,
    };
    let mut keep = b;
    while keep > a && lines[keep - 1].trim().is_empty() {
        keep -= 1;
    }
    let last_unterminated = b == lines.len() && lines.last().is_some_and(|l| eol_of(l).is_empty());
    let mut out: String = lines[..a].concat();
    if a == b && !lines[a - 1].ends_with('\n') {
        out.push_str(eol);
    }
    for l in new_body {
        out.push_str(l);
        out.push_str(eol);
    }
    out.push_str(&lines[keep..].concat());
    if last_unterminated && keep == b {
        // the original section ended at EOF without a line ending
        if let Some(s) = out.strip_suffix(eol) {
            out = s.to_string();
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "[A]\r\nx=1\r\ny=2\r\n\r\n[B]\r\nk=v\r\n\r\n[C]\r\nz=3";

    #[test]
    fn extract() {
        assert_eq!(extract_section(SAMPLE, "B").unwrap(), vec!["k=v"]);
        assert_eq!(extract_section(SAMPLE, "C").unwrap(), vec!["z=3"]);
        assert!(extract_section(SAMPLE, "D").is_none());
    }

    #[test]
    fn replace_keeps_rest_identical() {
        let out = replace_section(SAMPLE, "B", &["k=w".into(), "n=1".into()]).unwrap();
        assert_eq!(out, "[A]\r\nx=1\r\ny=2\r\n\r\n[B]\r\nk=w\r\nn=1\r\n\r\n[C]\r\nz=3");
        let out = replace_section(SAMPLE, "C", &["z=9".into()]).unwrap();
        assert_eq!(out, "[A]\r\nx=1\r\ny=2\r\n\r\n[B]\r\nk=v\r\n\r\n[C]\r\nz=9");
        let same = replace_section(SAMPLE, "A", &extract_section(SAMPLE, "A").unwrap()).unwrap();
        assert_eq!(same, SAMPLE);
    }

    #[test]
    fn replace_section_at_end_with_eol() {
        let t = "[A]\nx=1\n[B]\ny=2\n";
        assert_eq!(replace_section(t, "B", &["y=5".into()]).unwrap(), "[A]\nx=1\n[B]\ny=5\n");
    }
}
