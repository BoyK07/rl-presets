//! Parsers for the external name sources: TcNo `ids.json`, Steam `loginusers.vdf` and the Steam profile XML.
//! Pure functions on text; reading the files and priorities live in `accounts`.

use std::collections::BTreeMap;

/// TcNo Account Switcher `{ "<epic-id>": "<name>" }`; ids lower-cased, empty keys and names dropped.
pub fn parse_tcno(text: &str) -> BTreeMap<String, String> {
    let Ok(map) = serde_json::from_str::<BTreeMap<String, serde_json::Value>>(text.trim_start_matches('\u{feff}')) else { return BTreeMap::new() };
    map.into_iter()
        .filter_map(|(k, v)| {
            let name = v.as_str()?.trim().to_string();
            let id = k.trim().to_lowercase();
            (!id.is_empty() && !name.is_empty()).then_some((id, name))
        })
        .collect()
}

/// Quoted strings of one VDF line, with `\"`, `\\`, `\n` and `\t` unescaped.
fn vdf_strings(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    let mut esc = false;
    for c in line.chars() {
        if let Some(s) = cur.as_mut() {
            if esc {
                s.push(match c {
                    'n' => '\n',
                    't' => '\t',
                    other => other,
                });
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                out.extend(cur.take());
            } else {
                s.push(c);
            }
        } else if c == '"' {
            cur = Some(String::new());
        }
    }
    out
}

/// `PersonaName` per SteamID64 block of `config\loginusers.vdf`.
pub fn parse_loginusers(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        let s = vdf_strings(line);
        match s.as_slice() {
            [id] if id.len() >= 15 && id.bytes().all(|b| b.is_ascii_digit()) => current = Some(id.clone()),
            [key, value] if key.eq_ignore_ascii_case("PersonaName") => {
                if let Some(id) = &current {
                    if !value.trim().is_empty() {
                        out.insert(id.clone(), value.trim().to_string());
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// `<steamID><![CDATA[name]]></steamID>` from `steamcommunity.com/profiles/<id>/?xml=1`.
pub fn parse_steam_profile_xml(xml: &str) -> Option<String> {
    const OPEN: &str = "<steamID>";
    let rest = &xml[xml.find(OPEN)? + OPEN.len()..];
    let end = rest.find("</steamID>")?;
    let inner = rest[..end].trim();
    let name = match inner.strip_prefix("<![CDATA[").and_then(|c| c.strip_suffix("]]>")) {
        Some(cdata) => cdata.to_string(),
        None => inner.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&"),
    };
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tcno_ids() {
        let m = parse_tcno("\u{feff}{ \"0B84BB47131641E091B62E24DB44E77D\": \"Boy_Epic\", \"\": \"nobody\", \"aaaa\": \"  \", \"bbbb\": 5 }");
        assert_eq!(m.len(), 1);
        assert_eq!(m["0b84bb47131641e091b62e24db44e77d"], "Boy_Epic");
        assert!(parse_tcno("not json").is_empty());
    }

    #[test]
    fn loginusers_vdf() {
        let vdf = "\"users\"\n{\n\t\"76561198012345678\"\n\t{\n\t\t\"AccountName\"\t\t\"login_name\"\n\t\t\"PersonaName\"\t\t\"The \\\"Boy\\\"\"\n\t\t\"RememberPassword\"\t\t\"1\"\n\t}\n\t\"76561198099999999\"\n\t{\n\t\t\"PersonaName\"\t\t\"Second\"\n\t}\n}\n";
        let m = parse_loginusers(vdf);
        assert_eq!(m.len(), 2);
        assert_eq!(m["76561198012345678"], "The \"Boy\"");
        assert_eq!(m["76561198099999999"], "Second");
    }

    #[test]
    fn steam_xml() {
        let xml = "<?xml version=\"1.0\"?><profile><steamID64>76561198012345678</steamID64><steamID><![CDATA[Boy & <Co>]]></steamID><onlineState>online</onlineState></profile>";
        assert_eq!(parse_steam_profile_xml(xml).as_deref(), Some("Boy & <Co>"));
        assert_eq!(parse_steam_profile_xml("<profile><steamID>A &amp; B</steamID></profile>").as_deref(), Some("A & B"));
        assert_eq!(parse_steam_profile_xml("<response><error><![CDATA[The specified profile could not be found.]]></error></response>"), None);
        assert_eq!(parse_steam_profile_xml("<profile><steamID><![CDATA[]]></steamID></profile>"), None);
    }
}
