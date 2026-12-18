use super::*;

pub fn run(c: &Cluster, req: &Value) -> R<Value> {
    let state = execute(
        req,
        || c.inventory(),
        |path, post| c.request(path, post),
        || thread::sleep(Duration::from_millis(1200)),
    )?;
    // The cluster inventory can trail the node's current status by a few seconds.
    for _ in 0..6 {
        if c.inventory()?
            .iter()
            .any(|vm| vm.vmid == req["id"] && vm.status == state)
        {
            return Ok(state);
        }
        thread::sleep(Duration::from_secs(1));
    }
    Err("Node confirmed the action. Cluster inventory is delayed, refresh shortly.".into())
}

fn execute(
    req: &Value,
    inventory: impl FnOnce() -> R<Vec<Vm>>,
    mut request: impl FnMut(&str, bool) -> R<Value>,
    wait: impl Fn(),
) -> R<Value> {
    let node = field(req, "node")?;
    let id = req["id"].as_u64().ok_or("Missing VM ID")?;
    let action = field(req, "power")?;
    let (before, after) = match action {
        "start" => ("stopped", "running"),
        "shutdown" | "stop" => ("running", "stopped"),
        _ => return Err("Invalid power action".into()),
    };
    if !valid(node) || node == "." || node == ".." || req["kind"] != "qemu" || id == 0 {
        return Err("Invalid VM target".into());
    }
    let rows = inventory()?;
    if !rows.iter().any(|vm| {
        vm.vmid == id
            && vm.kind == "qemu"
            && vm.node == node
            && vm.name == req["vmName"]
            && vm.status == before
            && vm.template != 1
            && vm.template != true
    }) {
        return Err("VM or power state changed. Refresh and review the target.".into());
    }
    let base = format!("nodes/{node}/qemu/{id}/status");
    let task = request(&format!("{base}/{action}"), true)?;
    let upid = task
        .as_str()
        .filter(|s| s.starts_with("UPID:"))
        .ok_or("No task ID returned. Check the VM before retrying.")?;
    let mut encoded = String::new();
    for b in upid.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            encoded.push(b as char)
        } else {
            encoded.push_str(&format!("%{b:02X}"))
        }
    }
    let task_path = format!("nodes/{node}/tasks/{encoded}/status");
    let mut finished = false;
    for _ in 0..100 {
        if !finished {
            let state = request(&task_path, false)?;
            match state["status"].as_str() {
                Some("running") => {
                    wait();
                    continue;
                }
                Some("stopped") if state["exitstatus"] == "OK" => finished = true,
                Some("stopped") => {
                    return Err(format!(
                        "Task failed: {}",
                        state["exitstatus"].as_str().unwrap_or("unknown result")
                    )
                    .into())
                }
                _ => return Err("Unexpected task status. Refresh the VM before retrying.".into()),
            }
        }
        if request(&format!("{base}/current"), false)?["status"] == after {
            return Ok(json!(after));
        }
        wait();
    }
    Err("Power state not confirmed. Check the Proxmox task before retrying.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn vm(status: &str) -> R<Vec<Vm>> {
        Ok(serde_json::from_value(
            json!([{"node":"pve1","name":"db","vmid":108,"type":"qemu","status":status}]),
        )?)
    }
    fn req(action: &str) -> Value {
        json!({"node":"pve1","vmName":"db","id":108,"kind":"qemu","power":action})
    }
    #[test]
    fn checks_task_and_guest() {
        for action in ["start", "shutdown", "stop"] {
            let (before, after) = if action == "start" {
                ("stopped", "running")
            } else {
                ("running", "stopped")
            };
            let mut calls = 0;
            let result = execute(
                &req(action),
                || vm(before),
                |path, post| {
                    calls += 1;
                    assert_eq!(post, calls == 1);
                    if post {
                        assert_eq!(path, format!("nodes/pve1/qemu/108/status/{action}"));
                        return Ok(json!("UPID:pve1:a@b!x:"));
                    }
                    if calls < 4 {
                        assert_eq!(path, "nodes/pve1/tasks/UPID%3Apve1%3Aa%40b%21x%3A/status");
                        return Ok(if calls == 2 {
                            json!({"status":"running"})
                        } else {
                            json!({"status":"stopped","exitstatus":"OK"})
                        });
                    }
                    assert_eq!(path, "nodes/pve1/qemu/108/status/current");
                    Ok(json!({"status":if calls==4{before}else{after}}))
                },
                || {},
            )
            .unwrap();
            assert_eq!(result, after);
            assert_eq!(calls, 5);
        }
    }
    #[test]
    fn rejects_invalid_or_stale() {
        for (key, val) in [
            ("node", ".."),
            ("kind", "lxc"),
            ("vmName", "changed"),
            ("node", "pve2"),
            ("power", "reset"),
            ("power", "stop"),
        ] {
            let mut r = req("start");
            r[key] = json!(val);
            assert!(execute(
                &r,
                || vm("stopped"),
                |_, _| panic!("unexpected request"),
                || {}
            )
            .is_err());
        }
    }
    #[test]
    fn failed_shutdown_never_forces_stop() {
        let mut posts = 0;
        let err = execute(
            &req("shutdown"),
            || vm("running"),
            |path, post| {
                if post {
                    posts += 1;
                    assert!(path.ends_with("/shutdown"));
                    Ok(json!("UPID:pve1:123"))
                } else {
                    Ok(json!({"status":"stopped","exitstatus":"timeout"}))
                }
            },
            || {},
        )
        .unwrap_err();
        assert!(err.to_string().contains("timeout"));
        assert_eq!(posts, 1)
    }
}
