use super::*;

#[derive(Serialize, Deserialize, Clone)]
pub struct Connection {
    pub target: Target,
    pub auto: bool,
}
pub type Book = BTreeMap<String, Connection>;

pub fn valid_host(host: &str) -> bool {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return !ip.is_unspecified();
    }
    let dns = host.strip_suffix('.').unwrap_or(host);
    dns.len() <= 253
        && dns.split('.').all(|s| {
            !s.is_empty()
                && s.len() <= 63
                && !s.starts_with('-')
                && !s.ends_with('-')
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        })
}
pub fn validate(t: &Target) -> R<()> {
    if !valid_host(&t.ip) || !valid(&t.user) || t.port == 0 {
        return Err("Enter a valid hostname or IP address, username and port.".into());
    }
    Ok(())
}
fn path() -> R<PathBuf> {
    Ok(profile_path()?.with_file_name("connections.json"))
}
pub fn read() -> R<Book> {
    let file = path()?;
    if !file.try_exists()? {
        return Ok(Book::new());
    }
    Ok(serde_json::from_slice(&fs::read(file)?)?)
}
fn change(book: &mut Book, old: &str, entry: Option<(&str, Connection)>) -> R<()> {
    if !old.is_empty() && !book.contains_key(old) {
        return Err("Connection no longer exists. Refresh the list.".into());
    }
    if let Some((name, c)) = entry {
        validate(&c.target)?;
        if name.trim().is_empty() || name.chars().any(char::is_control) || name.chars().count() > 80
        {
            return Err("Use a connection name of 1–80 characters.".into());
        }
        if book
            .keys()
            .any(|k| k != old && k.eq_ignore_ascii_case(name))
        {
            return Err("That connection name is already in use.".into());
        }
        book.remove(old);
        book.insert(name.into(), c);
    } else {
        book.remove(old);
    }
    Ok(())
}
pub fn update(old: &str, entry: Option<(&str, Connection)>) -> R<Book> {
    let mut book = read()?;
    change(&mut book, old, entry)?;
    let file = path()?;
    fs::create_dir_all(file.parent().unwrap())?;
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, serde_json::to_vec(&book)?)?;
    fs::rename(tmp, file)?;
    Ok(book)
}
#[test]
fn addresses() {
    for h in [
        "server",
        "db.example.net",
        "192.0.2.17",
        "2001:db8::2",
        "localhost",
    ] {
        assert!(valid_host(h))
    }
    for h in [
        "",
        "0.0.0.0",
        "::",
        "-oProxyCommand=x",
        "u@host",
        "a..b",
        "a b",
        "host:22",
        "ssh://test",
        "a/b",
    ] {
        assert!(!valid_host(h))
    }
}
#[test]
fn edit_book() {
    let mut b = Book::new();
    let c:Connection=serde_json::from_value(json!({"target":{"ip":"db.internal","port":2222,"user":"ops","key":"","profile":"office","password":"never-store"},"auto":true})).unwrap();
    change(&mut b, "", Some(("East", c.clone()))).unwrap();
    assert!(change(&mut b, "", Some(("east", c.clone()))).is_err());
    change(&mut b, "East", Some(("West", c))).unwrap();
    let text = serde_json::to_string(&b).unwrap();
    assert!(!text.contains("never-store"));
    let mut b: Book = serde_json::from_str(&text).unwrap();
    assert_eq!(b["West"].target.port, 2222);
    change(&mut b, "West", None).unwrap();
    assert!(b.is_empty());
}
