//! Fork: live EffectCraft hosts, one per project (Ghostex's Editing control room, Elias 30 Oct
//! 2026: "different agents working on 3 different comps/projects each on its own project, and we
//! see them all on the canvas").
//!
//! The cards normally ask ONE EffectCraft (the host's port, [`super::set_control_port`]) and render
//! every other project in process from its saved file, so a project another EffectCraft holds
//! (a windowless `effectcraft-cli serve --control <port>`) showed its last save, never its agents'
//! unsaved edits. The host now names which EffectCraft holds which project
//! ([`set_live_hosts`]): a card of such a project asks that port for its frames, sound and tree,
//! checked first with `project.summary` (a port that holds another project is not used), and
//! keeps that port's revision apart from the others (each EffectCraft counts its own).
//!
//! A project with a live host is never opened by `effectcraft-cli` here (opening a project a
//! host holds makes that host save and stop): when its port doesn't answer, the card renders in
//! process from the saved file, which never announces itself as a host.
//!
//! Why keyed by project → port: one revision for every card made frames of a second EffectCraft
//! look stale forever (each EffectCraft counts its revision from its own start) or never refresh,
//! and the route was per app, not per project.

use std::path::PathBuf;

/// The most hosts kept.
const MAX_HOSTS: usize = 32;

/// (project key, port) of every live host the embedding app named.
static LIVE: std::sync::Mutex<Vec<(PathBuf, u16)>> = std::sync::Mutex::new(Vec::new());

/// The EffectCraft on `port` holds the project at `path`, for each pair; replaces the list (an
/// empty list forgets them all). Port 0 and empty paths are left out.
pub fn set_live_hosts(hosts: &[(String, u16)]) {
    let mut list: Vec<(PathBuf, u16)> = Vec::new();
    for (path, port) in hosts.iter().take(MAX_HOSTS) {
        if *port == 0 || path.trim().is_empty() {
            continue;
        }
        let key = super::key_of(path);
        if !list.iter().any(|(k, _)| *k == key) {
            list.push((key, *port));
        }
    }
    *LIVE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = list;
}

/// Every live host (project key, port).
pub fn live_hosts() -> Vec<(PathBuf, u16)> {
    LIVE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// The port of the live host holding `project` (as a card stores it).
pub fn live_port(project: &str) -> Option<u16> {
    if project.trim().is_empty() {
        return None;
    }
    let list = LIVE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if list.is_empty() {
        return None;
    }
    let key = super::key_of(project);
    list.iter().find(|(k, _)| *k == key).map(|(_, p)| *p)
}

/// The port a card of `project` asks when it isn't `main` (the host's own EffectCraft, which
/// keeps the usual route).
pub(crate) fn other_port(project: &str, main: u16) -> Option<u16> {
    live_port(project).filter(|p| *p != main)
}

/// `effectcraft.liveHosts {hosts?: [{project, port}]}`: names the live hosts when `hosts` is
/// given (replacing the list), then → `{hosts: [{project, port, revision}]}` (`revision`: the last
/// one its cards saw, absent before any).
pub(crate) fn control(app: &mut crate::FigApp, p: &serde_json::Value) -> Result<serde_json::Value, String> {
    use serde_json::{Value, json};
    if let Some(list) = p.get("hosts").filter(|v| !v.is_null()) {
        let list = list.as_array().ok_or("`hosts` is a list of {project, port}")?;
        let mut hosts = Vec::new();
        for h in list.iter().take(MAX_HOSTS) {
            let project = h.get("project").and_then(Value::as_str).ok_or("each host needs `project` (an .ecproj path)")?;
            let port = h
                .get("port")
                .and_then(Value::as_u64)
                .and_then(|p| u16::try_from(p).ok())
                .filter(|p| *p != 0)
                .ok_or("each host needs `port` (1–65535)")?;
            hosts.push((project.to_string(), port));
        }
        set_live_hosts(&hosts);
    }
    let out: Vec<Value> = live_hosts()
        .into_iter()
        .map(|(k, port)| {
            let mut h = json!({"project": k.to_string_lossy(), "port": port});
            if let Some(r) = app.effectcraft.host_revs.get(&k) {
                h["revision"] = json!(r);
            }
            h
        })
        .collect();
    Ok(json!({"hosts": out}))
}
