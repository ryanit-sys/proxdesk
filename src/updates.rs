use super::*;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repositories/1501673125/releases/latest";
const DOWNLOAD: &str = "https://github.com/ryanit-sys/proxdesk/releases/download";
#[derive(Debug, Clone)]
pub struct Release {
    version: String,
    hash: String,
    url: String,
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut nums = s.split('.').map(|n| n.parse::<u32>().ok());
    let parts = [nums.next()??, nums.next()??, nums.next()??];
    (nums.next().is_none() && s == format!("{}.{}.{}", parts[0], parts[1], parts[2]))
        .then_some(parts)
}
fn parse(v: &Value) -> R<Option<Release>> {
    if v["draft"] != false || v["prerelease"] != false {
        return Err("Not a stable release".into());
    }
    let tag = v["tag_name"]
        .as_str()
        .and_then(|t| t.strip_prefix('v'))
        .ok_or("Missing version")?;
    if version(tag).ok_or("Invalid version")? <= version(VERSION).unwrap() {
        return Ok(None);
    }
    let url = format!("{DOWNLOAD}/v{tag}/ProxDesk.exe");
    let asset = v["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["browser_download_url"] == url))
        .ok_or("No Windows release")?;
    let hash = asset["digest"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Missing release checksum")?;
    Ok(Some(Release {
        version: tag.to_owned(),
        hash: hash.into(),
        url,
    }))
}
fn check() -> R<Option<Release>> {
    let out = Command::new(system("curl.exe")?)
        .args([
            "-q",
            "-fsS",
            "--proto",
            "=https",
            "--max-time",
            "15",
            "--max-filesize",
            "1048576",
            "-A",
            "ProxDesk",
            API,
        ])
        .creation_flags(0x08000000)
        .output()?;
    if !out.status.success() {
        return Err("GitHub unavailable".into());
    }
    parse(&serde_json::from_slice(&out.stdout)?)
}
fn system(name: &str) -> R<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("SystemRoot").ok_or("Missing Windows directory")?)
            .join("System32")
            .join(name),
    )
}
#[derive(Default)]
pub struct Updates {
    pub automatic: bool,
    pub status: String,
    pub ready: Option<Release>,
    pub install: bool,
    pub(crate) pending: Option<mpsc::Receiver<Result<Option<Release>, ()>>>,
}
impl Updates {
    pub fn start(&mut self) {
        if self.pending.is_some() {
            return;
        }
        self.status = "Checking GitHub Releases…".into();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(check().map_err(|_| ()));
        });
    }
    pub fn poll(&mut self) {
        let Some(rx) = &self.pending else { return };
        let Ok(result) = rx.try_recv() else { return };
        self.pending = None;
        self.status = match result {
            Ok(Some(r)) => {
                let msg = format!("ProxDesk v{} is available.", r.version);
                self.ready = Some(r);
                msg
            }
            Ok(None) => "You have the latest stable version.".into(),
            Err(_) => "Could not verify the latest release. Try again later.".into(),
        };
    }
    pub fn finish(&self) -> R<()> {
        let Some(r) = &self.ready else { return Ok(()) };
        if !self.automatic && !self.install {
            return Ok(());
        }
        Command::new(system(r"WindowsPowerShell\v1.0\powershell.exe")?)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("install.ps1"),
            ])
            .env("PD_TARGET", std::env::current_exe()?)
            .env("PD_URL", &r.url)
            .env("PD_HASH", &r.hash)
            .env("PD_PID", std::process::id().to_string())
            .creation_flags(0x08000000)
            .spawn()?;
        Ok(())
    }
}
#[test]
fn stable_verified_assets_only() {
    let mut r = json!({"tag_name":"v99.0.1","draft":false,"prerelease":false,"assets":[{"browser_download_url":format!("{DOWNLOAD}/v99.0.1/ProxDesk.exe"),"digest":format!("sha256:{}","a".repeat(64))}]});
    assert!(parse(&r).unwrap().is_some());
    r["assets"][0]["digest"] = json!("sha256:bad");
    assert!(parse(&r).is_err());
    r["tag_name"] = json!("v1.0.0");
    assert!(parse(&r).unwrap().is_none());
    r["tag_name"] = json!("v2.1.1-beta");
    assert!(parse(&r).is_err());
    assert!(version("1.10.0") > version("1.9.0"));
}
