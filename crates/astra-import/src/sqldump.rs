//! Minimal reader for `INSERT INTO t (cols) VALUES (...), (...);` SQL dumps,
//! as produced by the old Philia-Space export. Values become strings
//! (`None` for NULL); quotes are unescaped (`''` -> `'`).

use anyhow::{bail, Context};

pub type Row = Vec<Option<String>>;

pub fn parse(sql: &str) -> anyhow::Result<Vec<Row>> {
    let b = sql.as_bytes();
    let mut i = 0;
    let mut rows = Vec::new();
    let skip_ws = |i: &mut usize| {
        while *i < b.len() && (b[*i] as char).is_ascii_whitespace() {
            *i += 1;
        }
    };
    loop {
        skip_ws(&mut i);
        while i < b.len() && matches!(b[i], b',' | b';') {
            i += 1;
            skip_ws(&mut i);
        }
        if i >= b.len() {
            break;
        }
        if sql[i..].starts_with("INSERT") {
            i = i + sql[i..].find("VALUES").context("INSERT without VALUES")? + "VALUES".len();
            continue;
        }
        if b[i] != b'(' {
            bail!("unexpected input at byte {i}: {:?}", &sql[i..(i + 30).min(sql.len())]);
        }
        i += 1;
        let mut row = Vec::new();
        loop {
            skip_ws(&mut i);
            if b[i] == b'\'' {
                let mut value = String::new();
                let mut j = i + 1;
                loop {
                    let k = j + sql[j..].find('\'').context("unterminated string")?;
                    value.push_str(&sql[j..k]);
                    if b.get(k + 1) == Some(&b'\'') {
                        value.push('\'');
                        j = k + 2;
                    } else {
                        i = k + 1;
                        break;
                    }
                }
                row.push(Some(value));
            } else {
                let end = i + sql[i..].find([',', ')']).context("unterminated value")?;
                let token = sql[i..end].trim();
                row.push(if token.eq_ignore_ascii_case("NULL") { None } else { Some(token.to_owned()) });
                i = end;
            }
            skip_ws(&mut i);
            match b[i] {
                b',' => i += 1,
                b')' => {
                    i += 1;
                    break;
                }
                c => bail!("unexpected {:?} at byte {i}", c as char),
            }
        }
        rows.push(row);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_values() {
        let sql = "INSERT INTO t (a, b, c) VALUES\n    ('x''y', NULL, 3),\n    ('multi\nline', 'b', -1);\n";
        let rows = super::parse(sql).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], vec![Some("x'y".into()), None, Some("3".into())]);
        assert_eq!(rows[1][0].as_deref(), Some("multi\nline"));
    }
}
