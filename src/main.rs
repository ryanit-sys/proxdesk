#![windows_subsystem = "windows"]
mod hostkeys;
mod updates;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    net::IpAddr,
    path::PathBuf,
    process::{Command, Stdio},
    ptr::null_mut,
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
type R<T> = Result<T, Box<dyn std::error::Error>>;
#[derive(Serialize, Deserialize, Clone)]
struct Cluster {
    #[serde(default)]
    tls: Tls,
    name: String,
    host: String,
    port: u16,
    token: Vec<u8>,
    user: String,
    targets: BTreeMap<u64, Target>,
    #[serde(default)]
    node_targets: BTreeMap<String, Target>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Target {
    #[serde(default)]
    profile: String,
    ip: IpAddr,
    user: String,
    port: u16,
    key: String,
}
#[derive(Serialize, Deserialize)]
struct Vm {
    vmid: u64,
    node: String,
    #[serde(rename(deserialize = "type"))]
    kind: String,
    status: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    template: Value,
}
fn protect(data: &[u8], encrypt: bool) -> R<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len().try_into()?,
        pbData: data.as_ptr() as _,
    };
    unsafe {
        let mut out = std::mem::zeroed();
        let ok = if encrypt {
            CryptProtectData(
                &input,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                1,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
                1,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Ok(bytes)
    }
}
fn valid(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && s.bytes()
            .all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x))
}
fn system(exe: &str) -> Command {
    Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join("System32")
            .join(exe),
    )
}
impl Cluster {
    fn get(&self, path: &str) -> R<Value> {
        if !valid(&self.host) {
            return Err("Invalid host".into());
        }
        let auth = String::from_utf8(protect(&self.token, false)?)?;
        let mut cmd = system("curl.exe");
        cmd.arg("-q");
        self.tls.apply(&mut cmd)?;
        let mut child = cmd
            .creation_flags(0x08000000)
            .args([
                "-gsS",
                "--max-time",
                "12",
                "-H",
                "@-",
                "-w",
                "\n%{http_code}",
                &format!("https://{}:{}/api2/json/{path}", self.host, self.port),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        writeln!(
            child.stdin.take().unwrap(),
            "Authorization: PVEAPIToken={auth}"
        )?;
        let result = child.wait_with_output()?;
        if !result.status.success() {
            let msg = String::from_utf8_lossy(&result.stderr);
            if result.status.code() == Some(60) {
                return Err(format!(
                    "{} • Check the CA, hostname and cluster TLS settings.",
                    msg.lines().next().unwrap_or("TLS error")
                )
                .into());
            }
            return Err(msg.into_owned().into());
        }
        let raw = String::from_utf8(result.stdout)?;
        let (body, status) = raw.rsplit_once('\n').ok_or("Missing HTTP status")?;
        if status != "200" {
            return Err(format!("HTTP {status} • {path}").into());
        }
        let mut v: Value = serde_json::from_str(body)?;
        Ok(v["data"].take())
    }
    fn inventory(&self) -> R<Vec<Vm>> {
        let mut rows: Vec<Vm> = serde_json::from_value(self.get("cluster/resources?type=vm")?)?;
        rows.retain(|v| {
            matches!(v.kind.as_str(), "qemu" | "lxc") && v.template != 1 && v.template != true
        });
        rows.sort_by_key(|v| v.vmid);
        Ok(rows)
    }
}
fn addresses(data: &Value) -> Vec<IpAddr> {
    let mut ips = vec![];
    for iface in data["result"]
        .as_array()
        .or_else(|| data.as_array())
        .into_iter()
        .flatten()
    {
        let mut values = vec![&iface["inet"], &iface["inet6"]];
        for a in iface["ip-addresses"].as_array().into_iter().flatten() {
            values.push(&a["ip-address"])
        }
        for x in values {
            if let Some(ip) = x
                .as_str()
                .and_then(|s| s.split('/').next()?.parse::<IpAddr>().ok())
            {
                if !ip.is_loopback()
                    && !ip.is_unspecified()
                    && !ip.is_multicast()
                    && !match ip {
                        IpAddr::V4(a) => a.is_link_local(),
                        IpAddr::V6(a) => a.is_unicast_link_local(),
                    }
                    && !ips.contains(&ip)
                {
                    ips.push(ip)
                }
            }
        }
    }
    ips.sort_by_key(|x| x.is_ipv6());
    ips
}
fn save(cs: &[Cluster]) -> R<()> {
    let dir = PathBuf::from(std::env::var("LOCALAPPDATA")?).join("PveDesk");
    fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, serde_json::to_vec_pretty(cs)?)?;
    fs::rename(tmp, dir.join("clusters.json"))?;
    Ok(())
}
#[test]
fn dpapi() {
    let t = b"test-secret";
    let x = protect(t, true).unwrap();
    assert_ne!(x, t);
    assert_eq!(protect(&x, false).unwrap(), t)
}
#[test]
fn qga() {
    assert_eq!(
        addresses(
            &serde_json::json!({"result":[{"ip-addresses":[{"ip-address":"127.0.0.1"},{"ip-address":"10.1.2.3"},{"ip-address":"fe80::2"}]}]})
        ),
        vec!["10.1.2.3".parse::<IpAddr>().unwrap()]
    )
}
#[test]
fn lxc() {
    assert_eq!(
        addresses(&serde_json::json!([{"inet":"192.168.1.3/24"}]))[0].to_string(),
        "192.168.1.3"
    )
}
use base64::Engine;
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize};
use serde_json::json;
use std::{
    io::Read,
    os::windows::process::CommandExt,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
mod desktop;
struct Session {
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    input: mpsc::Sender<String>,
    output: Arc<Mutex<Vec<u8>>>,
    done: bool,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}
fn start(t: Target, size: PtySize, auto: bool) -> R<Session> {
    if !valid(&t.user) || t.port == 0 || t.ip.is_unspecified() {
        return Err("Check the SSH address, port and username".into());
    }
    let mut cmd = CommandBuilder::new(
        PathBuf::from(std::env::var("SystemRoot")?).join("System32/OpenSSH/ssh.exe"),
    );
    // OpenSSH forwards TERM from the PTY client to interactive remote shells.
    cmd.env("TERM", "xterm-256color");
    cmd.args([
        "-tt",
        "-o",
        "StrictHostKeyChecking=ask",
        "-o",
        "ConnectTimeout=12",
        "-o",
        "ServerAliveInterval=30",
        "-p",
        &t.port.to_string(),
        "-l",
        &t.user,
    ]);
    if !t.key.is_empty() {
        if !std::path::Path::new(&t.key).is_file() {
            return Err("SSH key not found".into());
        }
        cmd.arg("-i");
        cmd.arg(&t.key);
    }

    if auto && !t.profile.is_empty() {
        let profiles = read_profiles()?;
        let profile = profiles
            .get(&t.profile)
            .ok_or("Profile removed. Select another login profile.")?;
        if profile.user != t.user {
            return Err("Profile username changed. Reopen the connection.".into());
        }
        if !profile.secret.is_empty() {
            configure_login(&mut cmd, &t, &profile.secret)?;
        }
    }
    cmd.arg(t.ip.to_string());
    spawn(cmd, size)
}
fn spawn(cmd: CommandBuilder, size: PtySize) -> R<Session> {
    let pair = portable_pty::native_pty_system().openpty(size)?;
    let mut rd = pair.master.try_clone_reader()?;
    let mut wr = pair.master.take_writer()?;
    let child = pair.slave.spawn_command(cmd)?;
    drop(pair.slave);
    let (input, rx) = mpsc::channel::<String>();
    thread::spawn(move || {
        for s in rx {
            if wr.write_all(s.as_bytes()).is_err() {
                break;
            }
        }
    });
    let output = Arc::new(Mutex::new(Vec::new()));
    let buf = output.clone();
    thread::spawn(move || {
        let mut tmp = [0; 16384];
        while let Ok(n) = rd.read(&mut tmp) {
            if n == 0 {
                break;
            }
            let mut b = buf.lock().unwrap();
            if b.len() > 2_000_000 {
                b.clear()
            }
            b.extend_from_slice(&tmp[..n]);
        }
    });
    Ok(Session {
        master: pair.master,
        child,
        input,
        output,
        done: false,
    })
}
#[derive(Serialize, Deserialize, Clone)]
struct Profile {
    user: String,
    port: u16,
    key: String,
    secret: Vec<u8>,
}
type Profiles = BTreeMap<String, Profile>;
fn profile_path() -> R<PathBuf> {
    Ok(PathBuf::from(std::env::var("LOCALAPPDATA")?).join("PveDesk/profiles.json"))
}
fn read_profiles() -> R<Profiles> {
    let path = profile_path()?;
    if path.try_exists()? {
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    } else {
        Ok(Profiles::new())
    }
}
fn write_profiles(items: &Profiles) -> R<()> {
    let path = profile_path()?;
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, serde_json::to_vec(items)?)?;
    fs::rename(tmp, path)?;
    Ok(())
}
struct App {
    profile_lock: Mutex<()>,
    clusters: Mutex<Vec<Cluster>>,
    sessions: Mutex<BTreeMap<u64, Session>>,
    next: AtomicU64,
}
fn field<'a>(v: &'a Value, k: &str) -> R<&'a str> {
    v[k].as_str().ok_or_else(|| format!("Missing {k}").into())
}
fn size(v: &Value) -> PtySize {
    PtySize {
        cols: v["cols"].as_u64().unwrap_or(100).clamp(10, 500) as _,
        rows: v["rows"].as_u64().unwrap_or(30).clamp(3, 300) as _,
        ..Default::default()
    }
}
impl App {
    fn dispatch(&self, v: Value) -> R<Value> {
        let op = field(&v, "op")?;
        if op == "layout" || op == "save_layout" {
            let _guard = self.profile_lock.lock().unwrap();
            let path = profile_path()?.with_file_name("layout.json");
            if op == "layout" {
                return Ok(fs::read(path)
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .unwrap_or(json!({})));
            }
            let layout = json!({"automatic":v["automatic"]!=false,"width":v["width"].as_u64().unwrap_or(320).clamp(230,1100),"font":v["font"].as_u64().unwrap_or(15).clamp(10,28),"collapsed":v["collapsed"]==true,"theme":if v["theme"]=="light"{"light"}else{"dark"}});
            fs::create_dir_all(path.parent().unwrap())?;
            let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
            fs::write(&tmp, serde_json::to_vec(&layout)?)?;
            fs::rename(tmp, path)?;
            return Ok(layout);
        }
        if matches!(op, "review_key" | "replace_key") {
            let _guard = self.profile_lock.lock().unwrap();
            return hostkeys::request(&v);
        }
        let name = v["name"].as_str().unwrap_or("");
        let id = v["id"].as_u64().unwrap_or(0);
        match op {
            "profiles" | "profile_save" | "profile_delete" => {
                let _guard = self.profile_lock.lock().unwrap();
                let mut items = read_profiles()?;
                if op == "profile_delete" {
                    items.remove(name);
                    write_profiles(&items)?;
                }
                if op == "profile_save" {
                    let user = field(&v, "user")?;
                    let port: u16 = serde_json::from_value(v["port"].clone())?;
                    let pass = field(&v, "password")?;
                    if name.trim().is_empty()
                        || !valid(user)
                        || port == 0
                        || pass.contains(['\r', '\n', '\0'])
                    {
                        return Err("Check profile name, username, password and port".into());
                    }
                    let secret = if !pass.is_empty() {
                        protect(pass.as_bytes(), true)?
                    } else if v["clear"] == true {
                        vec![]
                    } else {
                        items
                            .get(name)
                            .map(|p| p.secret.clone())
                            .unwrap_or_default()
                    };
                    items.insert(
                        name.into(),
                        Profile {
                            user: user.into(),
                            port,
                            key: field(&v, "key")?.into(),
                            secret,
                        },
                    );
                    write_profiles(&items)?;
                }
                return Ok(json!(items.iter().map(|(name,p)|json!({"name":name,"user":p.user,"port":p.port,"key":p.key,"hasPassword":!p.secret.is_empty()})).collect::<Vec<_>>()));
            }
            "close" => {
                let old = self.sessions.lock().unwrap().remove(&id);
                drop(old);
                return Ok(Value::Null);
            }
            "input" | "resize" => {
                let mut map = self.sessions.lock().unwrap();
                let s = map.get_mut(&id).ok_or("Session closed")?;
                if op == "resize" {
                    s.master.resize(size(&v))?
                } else {
                    s.input
                        .send(field(&v, "text")?.into())
                        .map_err(|_| "Disconnected")?
                }
                return Ok(Value::Null);
            }
            "list" => {
                return Ok(json!(self
                .clusters
                .lock()
                .unwrap()
                .iter()
                .map(
                    |c| json!({"name":c.name,"host":c.host,"user":c.user,"port":c.port,"tls":c.tls})
                )
                .collect::<Vec<_>>()))
            }
            "tls" => {
                let mut c = self
                    .clusters
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|c| c.name == name)
                    .cloned()
                    .ok_or("Cluster not found")?;
                c.tls = serde_json::from_value(v["tls"].clone())?;
                c.inventory()?;
                let mut cs = self.clusters.lock().unwrap();
                let mut tmp = cs.clone();
                tmp.iter_mut()
                    .find(|x| x.name == name && x.token == c.token)
                    .ok_or("Cluster changed")?
                    .tls = c.tls;
                save(&tmp)?;
                *cs = tmp;
                return Ok(Value::Null);
            }
            "add" => {
                let host = field(&v, "host")?;
                let user = field(&v, "user")?;
                let token = field(&v, "token")?;
                let secret = field(&v, "secret")?;
                if name.trim().is_empty()
                    || !valid(host)
                    || !valid(user)
                    || !token.contains('!')
                    || !token.contains('@')
                    || secret.is_empty()
                    || !token
                        .bytes()
                        .chain(secret.bytes())
                        .all(|b| b.is_ascii_graphic())
                {
                    return Err("Check the cluster name, host, username and token".into());
                }
                let c = Cluster {
                    tls: serde_json::from_value(v["tls"].clone())?,
                    name: name.into(),
                    host: host.into(),
                    port: serde_json::from_value(v["port"].clone())?,
                    user: user.into(),
                    token: protect(format!("{token}={secret}").as_bytes(), true)?,
                    targets: BTreeMap::new(),
                    node_targets: BTreeMap::new(),
                };
                c.inventory()?;
                let mut cs = self.clusters.lock().unwrap();
                if cs.iter().any(|x| x.name == name) {
                    return Err("Cluster already exists".into());
                }
                let mut tmp = cs.clone();
                tmp.push(c);
                save(&tmp)?;
                *cs = tmp;
                return Ok(Value::Null);
            }
            "remove" => {
                let mut cs = self.clusters.lock().unwrap();
                let mut tmp = cs.clone();
                tmp.retain(|x| x.name != name);
                save(&tmp)?;
                *cs = tmp;
                return Ok(Value::Null);
            }
            _ => (),
        }
        let c = self
            .clusters
            .lock()
            .unwrap()
            .iter()
            .find(|x| x.name == name)
            .cloned()
            .ok_or("Cluster not found")?;
        match op {
            "tree" => {
                let vms = c.inventory()?;
                let mut nodes: Vec<String> = vms.iter().map(|v| v.node.clone()).collect();
                if let Ok(Value::Array(ns)) = c.get("nodes") {
                    nodes.extend(
                        ns.iter()
                            .filter_map(|n| n["node"].as_str().map(String::from)),
                    )
                }
                nodes.sort();
                nodes.dedup();
                let mut warning = String::new();
                if vms.is_empty() {
                    if let Ok(permissions) = c.get("access/permissions") {
                        if permissions
                            .as_object()
                            .is_some_and(|m| m.values().all(|v| v.get("VM.Audit").is_none()))
                        {
                            warning="No VM.Audit permission detected. Grant the API token PVEAuditor on /vms with propagation, then refresh.".into();
                        }
                    }
                    if warning.is_empty() {
                        warning="No guests returned. Check VM.Audit on the API token and user. Templates are hidden.".into()
                    }
                }
                Ok(json!({"nodes":nodes,"vms":vms,"warning":warning}))
            }
            "check_target" => {
                let node = field(&v, "node")?;
                if !valid(node) {
                    return Err("Invalid node".into());
                }
                let cfg = c.get(&format!("nodes/{node}/qemu/{id}/config"))?;
                let ips = cloud_ips(&cfg);
                let ip: IpAddr = field(&v["target"], "ip")?.parse()?;
                Ok(json!({"changed":!ips.is_empty()&&!ips.contains(&ip),"ip":ips.first()}))
            }
            "saved_target" => {
                let target = if v["kind"] == "node" {
                    c.node_targets.get(field(&v, "node")?)
                } else {
                    c.targets.get(&id)
                };
                return Ok(json!(target));
            }
            "ips" => {
                let node = field(&v, "node")?;
                if !valid(node) {
                    return Err("Invalid node".into());
                }
                if v["kind"] == "node" {
                    let mut warning = String::new();
                    let mut ips = match c.get(&format!("nodes/{node}/network")) {
                        Ok(data) => node_ips(&data),
                        Err(e) => {
                            warning = e.to_string();
                            vec![]
                        }
                    };
                    if ips.is_empty() {
                        if let Ok(Value::Array(rows)) = c.get("cluster/status") {
                            for row in rows {
                                if row["name"] == node {
                                    if let Some(ip) =
                                        row["ip"].as_str().and_then(|s| s.parse::<IpAddr>().ok())
                                    {
                                        ips.push(ip)
                                    }
                                }
                            }
                        }
                    }
                    return Ok(
                        json!({"ips":ips,"saved":c.node_targets.get(node),"warning":warning}),
                    );
                }
                let mut ciuser = String::new();
                if v["kind"] == "qemu" {
                    if let Ok(cfg) = c.get(&format!("nodes/{node}/qemu/{id}/config")) {
                        ciuser = cfg["ciuser"].as_str().unwrap_or("").to_string();
                        let ips = cloud_ips(&cfg);
                        if !ips.is_empty() {
                            return Ok(
                                json!({"ips":ips,"ciuser":ciuser,"source":"Cloud-Init","saved":c.targets.get(&id),"warning":""}),
                            );
                        }
                    }
                }
                let (kind, path) = if v["kind"] == "qemu" {
                    ("qemu", "agent/network-get-interfaces")
                } else {
                    ("lxc", "interfaces")
                };
                let mut warning = String::new();
                let ips = match c.get(&format!("nodes/{node}/{kind}/{id}/{path}")) {
                    Ok(d) => addresses(&d),
                    Err(e) => {
                        warning = e.to_string();
                        vec![]
                    }
                };
                Ok(
                    json!({"ips":ips,"ciuser":ciuser,"source":if kind=="qemu"{"Guest Agent"}else{"LXC"},"saved":c.targets.get(&id),"warning":warning}),
                )
            }
            "open" => {
                let target: Target = serde_json::from_value(v["target"].clone())?;
                let session = start(target.clone(), size(&v), v["autoLogin"] == true)?;
                if v["save"] == true {
                    let mut cs = self.clusters.lock().unwrap();
                    let mut tmp = cs.clone();
                    let cluster = tmp
                        .iter_mut()
                        .find(|x| x.name == name)
                        .ok_or("Cluster removed")?;
                    if v["kind"] == "node" {
                        cluster
                            .node_targets
                            .insert(field(&v, "node")?.into(), target);
                    } else {
                        cluster.targets.insert(id, target);
                    }
                    save(&tmp)?;
                    *cs = tmp;
                }
                let num = self.next.fetch_add(1, Ordering::Relaxed);
                self.sessions.lock().unwrap().insert(num, session);
                Ok(json!(num))
            }
            _ => Err("Unknown request".into()),
        }
    }
}

fn configure_login(cmd: &mut CommandBuilder, t: &Target, secret: &[u8]) -> R<()> {
    let helper = std::env::current_exe()?;
    cmd.env("SSH_ASKPASS", helper);
    cmd.env("SSH_ASKPASS_REQUIRE", "force");
    cmd.env("DISPLAY", "proxdesk");
    cmd.env(
        "PROXDESK_PASSWORD_BLOB",
        base64::engine::general_purpose::STANDARD.encode(secret),
    );
    cmd.env("PROXDESK_LOGIN", format!("{}@{}", t.user, t.ip));
    cmd.args([
        "-o",
        "NumberOfPasswordPrompts=1",
        "-o",
        "KbdInteractiveAuthentication=no",
        "-o",
        "PreferredAuthentications=publickey,password",
        "-o",
        "PasswordAuthentication=yes",
    ]);
    Ok(())
}
fn matches_password(prompt: &str, login: &str) -> bool {
    prompt.trim_end() == format!("{login}'s password:")
}
fn answer() -> R<()> {
    let prompt = std::env::args().nth(1).ok_or("Missing SSH prompt")?;
    let login = std::env::var("PROXDESK_LOGIN")?;
    if matches_password(&prompt, &login) {
        let blob = base64::engine::general_purpose::STANDARD
            .decode(std::env::var("PROXDESK_PASSWORD_BLOB")?)?;
        let mut pw = protect(&blob, false)?;
        pw.push(b'\n');
        let result = io::stdout().write_all(&pw);
        pw.fill(0);
        result?;
        io::stdout().flush()?;
        return Ok(());
    }
    if prompt.contains("authenticity of host") && prompt.contains("fingerprint") {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let msg: Vec<u16> =
            format!("{login}\n\n{prompt}\n\nVerify the fingerprint before trusting this host.\0")
                .encode_utf16()
                .collect();
        let title: Vec<u16> = "ProxDesk • New SSH host\0".encode_utf16().collect();
        let result = unsafe {
            MessageBoxW(
                null_mut(),
                msg.as_ptr(),
                title.as_ptr(),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND,
            )
        };
        if result == IDYES {
            println!("yes");
            return Ok(());
        }
    }
    Err("Unexpected prompt".into())
}
#[test]
fn only_expected_login() {
    assert!(matches_password(
        "root@10.1.1.2's password: ",
        "root@10.1.1.2"
    ));
    for p in [
        "sudo password:",
        "root@10.1.1.3's password:",
        "Enter passphrase for key:",
        "user@10.1.1.2's password:",
    ] {
        assert!(!matches_password(p, "root@10.1.1.2"))
    }
}
fn main() {
    if std::env::var_os("PROXDESK_PASSWORD_BLOB").is_some() {
        std::process::exit(if answer().is_ok() { 0 } else { 1 });
    }

    if let Err(e) = run() {
        let _ = Command::new("msg.exe")
            .args(["*", &format!("ProxDesk • {e}")])
            .creation_flags(0x08000000)
            .status();
    }
}
fn run() -> R<()> {
    let path = PathBuf::from(std::env::var("LOCALAPPDATA")?).join("PveDesk/clusters.json");
    let clusters = if path.try_exists()? {
        serde_json::from_slice(&fs::read(path)?)?
    } else {
        vec![]
    };
    let app = Arc::new(App {
        profile_lock: Mutex::new(()),
        clusters: Mutex::new(clusters),
        sessions: Mutex::new(BTreeMap::new()),
        next: AtomicU64::new(1),
    });
    desktop::launch(app)
}
#[test]
fn independent_consoles() {
    let open = || {
        let mut cmd = CommandBuilder::new("C:\\Windows\\System32\\cmd.exe");
        cmd.arg("/Q");
        cmd.arg("/D");
        spawn(cmd, size(&Value::Null)).unwrap()
    };
    let a = open();
    let b = open();
    a.input.send("echo one123\r".into()).unwrap();
    b.input.send("echo two456\r".into()).unwrap();
    thread::sleep(Duration::from_millis(1200));
    let read = |s: &Session| String::from_utf8_lossy(&s.output.lock().unwrap()).into_owned();
    assert!(read(&a).contains("one123"));
    assert!(!read(&b).contains("one123"));
    drop(a);
    b.input.send("echo three789\r".into()).unwrap();
    thread::sleep(Duration::from_millis(500));
    assert!(read(&b).contains("three789"));
}

#[derive(Default, Serialize, Deserialize, Clone)]
struct Tls {
    skip: bool,
    ca: String,
    relaxed: bool,
}
impl Tls {
    fn apply(&self, cmd: &mut Command) -> R<()> {
        if self.skip {
            cmd.arg("--insecure");
        } else {
            if !self.ca.is_empty() {
                let path = std::path::Path::new(&self.ca);
                if !path.is_absolute() || !path.is_file() {
                    return Err("Enter an absolute path to a CA PEM file".into());
                }
                cmd.arg("--cacert").arg(path);
            }
            if self.relaxed {
                cmd.arg("--ssl-revoke-best-effort");
            }
        }
        Ok(())
    }
}
#[test]
fn tls_defaults() {
    let c: Cluster = serde_json::from_str(
        r#"{"name":"a","host":"a","port":8006,"token":[],"user":"u","targets":{}}"#,
    )
    .unwrap();
    let mut cmd = system("curl.exe");
    c.tls.apply(&mut cmd).unwrap();
    assert_eq!(cmd.get_args().count(), 0);
}
#[test]
#[ignore = "requires a local TLS fixture"]
fn local_tls() {
    let dir = PathBuf::from(std::env::var("TEST_TLS_DIR").unwrap());
    let mut c = Cluster {
        name: "a".into(),
        host: "127.0.0.1".into(),
        port: fs::read_to_string(dir.join("tls.port"))
            .unwrap()
            .parse()
            .unwrap(),
        token: protect(b"dummy", true).unwrap(),
        user: "u".into(),
        targets: BTreeMap::new(),
        node_targets: BTreeMap::new(),
        tls: Tls::default(),
    };
    assert!(c.inventory().err().unwrap().to_string().contains("60"));
    c.tls.skip = true;
    assert!(c.inventory().is_ok());
    c.tls.skip = false;
    c.tls.relaxed = true;

    c.tls.ca = dir.join("wrong.pem").display().to_string();
    assert!(c.inventory().is_err());
    c.tls.ca = dir.join("test ca.pem").display().to_string();
    c.inventory().unwrap();
    c.host = "localhost".into();
    assert!(c.inventory().is_err());
}

fn node_ips(data: &Value) -> Vec<IpAddr> {
    let mut ips = vec![];
    for nic in data.as_array().into_iter().flatten() {
        if nic["active"] == 0 || nic["active"] == false {
            continue;
        }
        let name = nic["iface"].as_str().unwrap_or("").to_ascii_lowercase();
        let rank = if name.contains("mgmt") || name.contains("management") {
            0
        } else if nic["gateway"].is_string() {
            1
        } else {
            2
        };
        for key in ["address", "address6", "cidr", "cidr6"] {
            if let Some(ip) = nic[key]
                .as_str()
                .and_then(|s| s.split('/').next()?.parse::<IpAddr>().ok())
            {
                if !ip.is_loopback()
                    && !ip.is_unspecified()
                    && !ip.is_multicast()
                    && !matches!(ip,IpAddr::V6(a) if a.is_unicast_link_local())
                {
                    ips.push((rank, ip))
                }
            }
        }
    }
    ips.sort();
    let mut result = vec![];
    for (_, ip) in ips {
        if !result.contains(&ip) {
            result.push(ip)
        }
    }
    result
}
#[test]
fn management_first() {
    let ips = node_ips(
        &json!([{"iface":"ceph","address":"10.0.0.1"},{"iface":"mgmt","address":"192.168.1.10","cidr":"192.168.1.10/24"},{"iface":"lo","address":"127.0.0.1"}]),
    );
    assert_eq!(ips.len(), 2);
    assert_eq!(ips[0].to_string(), "192.168.1.10");
}

fn cloud_ips(cfg: &Value) -> Vec<IpAddr> {
    let mut out = vec![];
    for key in ["ip", "ip6"] {
        for idx in 0..32 {
            if let Some(line) = cfg[format!("ipconfig{idx}")].as_str() {
                for pair in line.split(',') {
                    if let Some((k, value)) = pair.split_once('=') {
                        if k.trim() != key {
                            continue;
                        }
                        if let Some(ip) = value
                            .trim()
                            .split('/')
                            .next()
                            .and_then(|s| s.parse::<IpAddr>().ok())
                        {
                            if !ip.is_unspecified()
                                && !ip.is_loopback()
                                && !ip.is_multicast()
                                && !out.contains(&ip)
                            {
                                out.push(ip)
                            }
                        }
                    }
                }
            }
        }
    }
    out
}
#[test]
fn ci_addresses() {
    let ips = cloud_ips(
        &json!({"ipconfig0":"ip=192.0.2.17/24,gw=192.0.2.1","ipconfig1":"ip=dhcp,ip6=auto","ipconfig2":"ip=10.0.1.5/24"}),
    );
    assert_eq!(ips.len(), 2);
    assert_eq!(ips[0].to_string(), "192.0.2.17");
    assert!(cloud_ips(&json!({"ipconfig0":"ip=dhcp"})).is_empty())
}

#[test]
fn vm_kind_roundtrip() {
    let vm: Vm =
        serde_json::from_value(json!({"type":"qemu","vmid":1002,"node":"pve2","status":"running"}))
            .unwrap();
    assert_eq!(json!(vm)["kind"], "qemu");
}
