//! A launcher's explicit choice for this start. Never run a console command.
use std::path::Path;
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub(crate) struct Choice {
    pub address: String,
    pub fingerprint: String,
    pub story: Option<bool>,
}

fn parse(line: &str) -> Option<Choice> {
    let mut fields = line.split_ascii_whitespace();
    let address = fields.next()?;
    let pin = fields.next()?;
    let story = match fields.next()? {
        "free" => Some(false),
        "story" => Some(true),
        "any" => None,
        _ => return None,
    };
    if fields.next().is_some() || pin.len() != 64 || !pin.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(Choice {
        address: address.to_owned(),
        fingerprint: pin.to_ascii_lowercase(),
        story,
    })
}

// An invalid choice must not put the player on a different remembered server.
pub(crate) fn take(dir: &Path) -> Result<Option<Choice>, ()> {
    use std::io::Read;
    let path = dir.join("launch-join.txt");
    let meta = match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() => m,
        _ => return Err(()),
    };
    let mut text = String::new();
    let age = meta.modified().ok().and_then(|t| t.elapsed().ok());
    let read = std::fs::File::open(&path).and_then(|f| f.take(513).read_to_string(&mut text));
    std::fs::remove_file(path).map_err(|_| ())?;
    if read.is_err() || text.len() > 512 || !age.is_some_and(|a| a <= Duration::from_secs(900)) {
        return Err(());
    }
    parse(&text).map(Some).ok_or(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_pin_and_explicit_mode() {
        let pin = "ab".repeat(32);
        for (word, expected) in [("story", Some(true)), ("free", Some(false)), ("any", None)] {
            let row = parse(&format!("target {} {word}\n", pin.to_uppercase())).unwrap();
            assert_eq!(row.story, expected);
            assert_eq!(row.fingerprint, pin);
        }
        for bad in ["target", "target short free", "target missing story extra"] {
            assert!(parse(bad).is_none());
        }
        assert!(parse(&format!("target {pin} unknown")).is_none());
        assert!(parse(&format!("target {pin} free\njoin")).is_none());
        assert!(parse(&format!("target {} free", "xy".repeat(32))).is_none());
    }

    #[test]
    fn one_shot_and_expiry() {
        let dir = std::env::temp_dir().join(format!("sixm-choice-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("launch-join.txt");
        let text = format!("target {} free", "ab".repeat(32));
        std::fs::write(&file, &text).unwrap();
        assert_eq!(take(&dir), Ok(parse(&text)));
        assert_eq!(take(&dir), Ok(None));
        std::fs::write(&file, &text).unwrap();
        let past = std::time::SystemTime::now() - Duration::from_secs(901);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(past)
            .unwrap();
        assert_eq!(take(&dir), Err(()));
        assert_eq!(take(&dir), Ok(None));
        std::fs::write(&file, "bad").unwrap();
        assert_eq!(take(&dir), Err(()));
        assert_eq!(take(&dir), Ok(None));
        std::fs::remove_dir(dir).unwrap();
    }
}
