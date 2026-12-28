//! Finds a font of this computer by its exact name, so that a PDF set in Helvetica can be edited
//! with the Helvetica that is installed.

use std::sync::OnceLock;

fn installed() -> &'static fontdb::Database {
    static DB: OnceLock<fontdb::Database> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        db
    })
}

/// Names differ in spaces, hyphens and commas between PDFs and font files.
fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

pub fn find(name: &str) -> Option<Vec<u8>> {
    let want = plain(name);
    let short = want.strip_suffix("regular").unwrap_or(&want);
    let db = installed();
    let face = db.faces().find(|f| {
        let n = plain(&f.post_script_name);
        n == want || n.strip_suffix("regular").unwrap_or(&n) == short
    })?;
    db.with_face_data(face.id, single)?
}

fn u32_at(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// Takes one font out of a collection; a file with a single font stays as it is.
fn single(data: &[u8], index: u32) -> Option<Vec<u8>> {
    if data.get(..4)? != b"ttcf" {
        return Some(data.to_vec());
    }
    let start = u32_at(data, 12 + index as usize * 4)?;
    let count = u16::from_be_bytes(data.get(start + 4..start + 6)?.try_into().ok()?) as usize;
    let head = 12 + count * 16;
    let mut out = data.get(start..start + head)?.to_vec();
    for i in 0..count {
        let at = 12 + i * 16;
        let (from, len) = (u32_at(&out, at + 8)?, u32_at(&out, at + 12)?);
        let to = out.len() as u32;
        out[at + 8..at + 12].copy_from_slice(&to.to_be_bytes());
        out.extend(data.get(from..from + len)?);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_collection_gives_a_font_of_its_own() {
        // Two fonts that share one table.
        let mut c = b"ttcf\0\x01\0\0\0\0\0\x02".to_vec();
        c.extend(20u32.to_be_bytes());
        c.extend(48u32.to_be_bytes());
        for tag in [b"aaaa", b"bbbb"] {
            c.extend(b"\0\x01\0\0\0\x01\0\0\0\0\0\0");
            c.extend(tag);
            c.extend([0; 4]);
            c.extend(76u32.to_be_bytes());
            c.extend(5u32.to_be_bytes());
        }
        c.extend(b"hello");
        let f = single(&c, 1).unwrap();
        assert_eq!(&f[12..16], b"bbbb");
        assert_eq!(u32_at(&f, 20), Some(28));
        assert_eq!(&f[28..33], b"hello");
        assert_eq!(f.len(), 36);
    }

    #[test]
    fn names_are_compared_loosely() {
        assert_eq!(plain("Times New Roman,Bold"), plain("TimesNewRoman-Bold"));
    }
}
