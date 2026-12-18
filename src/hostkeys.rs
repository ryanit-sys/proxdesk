use super::*;
use std::path::Path;
fn openssh(tool: &str) -> Command {
    let mut cmd = system(&format!("OpenSSH\\{tool}.exe"));
    cmd.creation_flags(0x08000000);
    cmd
}
fn fingerprint(line: &str) -> R<String> {
    let mut cmd = openssh("ssh-keygen")
        .args(["-E", "sha256", "-lf", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    writeln!(cmd.stdin.take().unwrap(), "{line}")?;
    let out = cmd.wait_with_output()?;
    if !out.status.success() {
        return Err("Invalid host key".into());
    }
    Ok(String::from_utf8(out.stdout)?
        .split_whitespace()
        .nth(1)
        .filter(|x| x.starts_with("SHA256:"))
        .ok_or("Missing fingerprint")?
        .into())
}
fn host(ip: &str, port: u16) -> String {
    if port == 22 {
        ip.to_string()
    } else {
        format!("[{ip}]:{port}")
    }
}
fn scan(ip: &str, port: u16) -> R<Vec<(String, String)>> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let name = format!("proxdesk-host-{stamp}.tmp");
    let dir = std::env::temp_dir();
    let tmp = dir.join(&name);
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let probe = openssh("ssh")
        .current_dir(&dir)
        .args([
            "-F",
            "NUL",
            "-T",
            "-o",
            "ConnectTimeout=6",
            "-o",
            "BatchMode=yes",
            "-o",
            "PreferredAuthentications=none",
            "-o",
            "PubkeyAuthentication=no",
            "-o",
            "PasswordAuthentication=no",
            "-o",
            "KbdInteractiveAuthentication=no",
            "-o",
            "GlobalKnownHostsFile=NUL",
            "-o",
            "StrictHostKeyChecking=accept-new",
            "-o",
            &format!("UserKnownHostsFile={name}"),
            "-o",
            "HashKnownHosts=no",
            "-o",
            "UpdateHostKeys=no",
            "-p",
            &port.to_string(),
            "-l",
            "proxdesk-hostcheck",
            &ip.to_string(),
            "exit",
        ])
        .output();
    let content = fs::read_to_string(&tmp);
    let _ = fs::remove_file(&tmp);
    let result = probe?;
    let content = content?;
    if content.is_empty() {
        return Err(format!(
            "No key received. {}",
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    let mut keys = vec![];
    for line in content.lines() {
        let parts: Vec<_> = line.split_whitespace().collect();
        if parts.len() != 3
            || !matches!(
                parts[1],
                "ssh-ed25519"
                    | "ecdsa-sha2-nistp256"
                    | "ecdsa-sha2-nistp384"
                    | "ecdsa-sha2-nistp521"
                    | "ssh-rsa"
            )
        {
            continue;
        }
        let key = format!("{} {} {}", host(ip, port), parts[1], parts[2]);
        keys.push((fingerprint(&key)?, key));
    }
    if keys.is_empty() {
        return Err("Could not read host keys. Check IP, SSH port and Windows OpenSSH.".into());
    }
    Ok(keys)
}
fn current(path: &Path, h: &str) -> R<(Vec<u8>, Vec<usize>)> {
    if !path.try_exists()? {
        return Ok((Vec::new(), Vec::new()));
    }
    let original = fs::read(path)?;
    let out = openssh("ssh-keygen")
        .args(["-F", h, "-f"])
        .arg(path)
        .output()?;
    if !out.status.success()
        && (out.status.code() != Some(1) || !out.stderr.is_empty() || !out.stdout.is_empty())
    {
        return Err("Could not inspect known_hosts. Check its contents and permissions.".into());
    }
    let mut lines = vec![];
    for line in String::from_utf8(out.stdout)?
        .lines()
        .filter(|l| l.starts_with("# Host "))
    {
        if let Some(n) = line
            .split("found: line ")
            .nth(1)
            .and_then(|x| x.split_whitespace().next()?.parse::<usize>().ok())
        {
            lines.push(n)
        }
    }
    if lines.is_empty() && out.status.success() {
        return Err("Could not identify existing host key lines.".into());
    }
    let raw = std::str::from_utf8(&original)?;
    for n in &lines {
        let label = raw
            .lines()
            .nth(n - 1)
            .and_then(|l| l.split_whitespace().next())
            .ok_or("Malformed entry")?;
        if label != h && (!label.starts_with("|1|") || label.contains(',')) {
            return Err("Shared, wildcard or marked entries require manual review.".into());
        }
    }
    Ok((original, lines))
}
fn replace(
    path: &Path,
    h: &str,
    key: &str,
    expected: &str,
    reviewed: &[String],
) -> R<Option<PathBuf>> {
    if fingerprint(key)? != expected || key.split_whitespace().next() != Some(h) {
        return Err("Fingerprint mismatch. No changes made.".into());
    }
    let (original, lines) = current(path, h)?;
    if saved_keys(&original, &lines)? != reviewed {
        return Err("Saved keys changed. Review again.".into());
    }
    if lines.is_empty() {
        fs::create_dir_all(path.parent().ok_or("Missing SSH directory")?)?;
        let mut options = fs::OpenOptions::new();
        options.append(true);
        if !path.try_exists()? {
            options.create_new(true);
        } else if fs::read(path)? != original {
            return Err("known_hosts changed. Review again.".into());
        }
        let mut file = options.open(path)?;
        let separator = if original.is_empty() || original.ends_with(b"\n") {
            ""
        } else {
            "\n"
        };
        file.write_all(format!("{separator}{key}\n").as_bytes())?;
        file.sync_all()?;
        return Ok(None);
    }
    let mut updated = Vec::new();
    for (i, line) in original.split_inclusive(|b| *b == 10).enumerate() {
        if !lines.contains(&(i + 1)) {
            updated.extend_from_slice(line)
        }
    }
    if !updated.is_empty() && !updated.ends_with(b"\n") {
        updated.push(10)
    }
    writeln!(updated, "{key}")?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let backup = path.with_file_name(format!("known_hosts.proxdesk-{stamp}.bak"));
    let tmp = path.with_file_name(format!("known_hosts.proxdesk-{stamp}.tmp"));
    for (p, data) in [(&backup, &original), (&tmp, &updated)] {
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(p)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    if fs::read(path)? != original {
        let _ = fs::remove_file(tmp);
        return Err("known_hosts changed. Review again.".into());
    }
    fs::rename(tmp, path)?;
    Ok(Some(backup))
}
fn saved_keys(original: &[u8], lines: &[usize]) -> R<Vec<String>> {
    let raw = std::str::from_utf8(original)?;
    lines
        .iter()
        .map(|n| fingerprint(raw.lines().nth(n - 1).ok_or("Malformed host key")?))
        .collect()
}
pub fn request(v: &Value) -> R<Value> {
    let t: Target = serde_json::from_value(v["target"].clone())?;
    connections::validate(&t)?;
    let h = host(&t.ip, t.port);
    let path = PathBuf::from(std::env::var("USERPROFILE")?).join(".ssh/known_hosts");
    let (original, lines) = current(&path, &h)?;
    let keys = scan(&t.ip, t.port)?;
    if v["op"] == "review_key" {
        let old = saved_keys(&original, &lines)?;
        return Ok(
            json!({"old":old,"new":keys.iter().map(|(fp,k)|json!([k.split_whitespace().nth(1),fp])).collect::<Vec<_>>()}),
        );
    }
    let expected = field(v, "expected")?;
    let (_, key) = keys
        .iter()
        .find(|(fp, _)| fp == expected)
        .ok_or("The server key changed after review. No changes made. Cancel and review again.")?;
    let reviewed: Vec<String> = serde_json::from_value(v["old"].clone())?;
    Ok(json!(replace(&path, &h, key, expected, &reviewed)?))
}
#[test]
fn scoped_update() {
    let dir = std::env::temp_dir().join(format!("proxdesk-keytest-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("known_hosts");
    let h = host("127.0.0.1", 2222);
    let mut keys = vec![];
    for i in 0..2 {
        let f = dir.join(format!("k{i}"));
        assert!(openssh("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-f"])
            .arg(&f)
            .status()
            .unwrap()
            .success());
        keys.push(fs::read_to_string(f.with_extension("pub")).unwrap())
    }
    let orig = format!("127.0.0.1 {}{h} {}", keys[0], keys[0]);
    fs::write(&path, &orig).unwrap();
    let key = format!("{h} {}", keys[1].trim());
    let reviewed = vec![fingerprint(&keys[0]).unwrap()];
    assert!(replace(&path, &h, &key, "wrong", &reviewed).is_err());
    let fresh = dir.join("new-user/.ssh/known_hosts");
    let fp = fingerprint(&key).unwrap();
    assert!(current(&fresh, &h).unwrap().1.is_empty());
    assert!(!fresh.exists());
    assert!(replace(&fresh, &h, &key, &fp, &[]).unwrap().is_none());
    assert_eq!(current(&fresh, &h).unwrap().1, vec![1]);
    assert!(replace(&fresh, &h, &key, &fp, &[]).is_err());
    let other = format!("localhost {}", keys[0].trim());
    assert!(replace(&fresh, "localhost", &other, &reviewed[0], &[])
        .unwrap()
        .is_none());
    assert_eq!(
        fs::read_to_string(&fresh).unwrap(),
        format!("{key}\n{other}\n")
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), orig);
    let backup = replace(&path, &h, &key, &fp, &reviewed).unwrap().unwrap();
    assert_eq!(fs::read_to_string(backup).unwrap(), orig);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("127.0.0.1 {}{key}\n", keys[0])
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore]
fn verify_read_only() {
    let ip: IpAddr = std::env::var("TEST_SSH_IP").unwrap().parse().unwrap();
    let path = PathBuf::from(std::env::var("USERPROFILE").unwrap()).join(".ssh/known_hosts");
    let before = fs::read(&path).unwrap();
    let port: u16 = std::env::var("TEST_SSH_PORT")
        .unwrap_or("22".into())
        .parse()
        .unwrap();
    let data =
        request(&json!({"op":"review_key","target":{"ip":ip,"port":port,"user":"test","key":""}}))
            .unwrap();
    println!(
        "{} saved, {}",
        data["old"].as_array().unwrap().len(),
        data["new"]
    );
    assert_eq!(fs::read(path).unwrap(), before)
}
