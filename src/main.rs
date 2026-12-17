use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
    time::Duration,
};
use wait_timeout::ChildExt;
mod messages;
mod motivation;
mod swarm;
#[cfg(test)]
mod tests;
use messages::prompt;

const GATE: &str = include_str!("../Gate.lean");
const DIRECTOR: &str = include_str!("../coordinator.toml");
const VERSION: &str = "CZ4";
const HELP: &str = r#"Coordinator Z 0.4
coord compare <plain-run> <tone-run> <structure-run> <both-run>
COORD_PROMPT_ARM selects plain, tone, structure or both (default) for new runs.
coord discover <repo> "<objective>" <new-directory> [research.json] (read-only Codex draft)
coord swarm <repo> <trusted-plan.json> <new-run-directory> [max-calls]
coord swarm-resume <repo> <same-trusted-plan.json> <run-directory> [max-calls]
coord swarm-demo <new-directory> (offline parallel example)
coord bench <new-directory> [lines] (offline synthetic comparison)
Swarm runs trusted plan commands on the host. Use a disposable isolated machine.
coord run <clean-git-repo> "<objective>" <new-run-directory> [max-calls]
coord resume <run-directory> [max-calls]
coord status <run-directory>
coord check
coord demo      (offline example, requires Lean only)

Use an empty new location outside the repo. The default per-invocation limit is
32 Codex sessions. A paused run can be resumed. Live runs and swarms dispatch
Codex. Swarms merge isolated changes locally. Source checkouts remain untouched.
Use COORD_CODEX and COORD_LEAN to specify absolute executable paths.
COORD_TIMEOUT sets the timeout in seconds per call, default 1800.
Use a trusted isolated machine with no ambient write connectors. Sessions can incur
costs. Only resume your own trusted runs. A status report concerns the saved
candidate, not later upstream changes. No persistent service is installed."#;

fn sha(data: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn policy() -> String {
    sha(format!(
        "{VERSION}{GATE}{DIRECTOR}{}",
        concat!(
            include_str!("main.rs"),
            include_str!("messages.rs"),
            include_str!("motivation.rs"),
            include_str!("swarm.rs"),
            include_str!("../Delivery.lean")
        )
    ))
}
fn exe(key: &str, base: &str) -> PathBuf {
    if let Some(p) = env::var_os(key) {
        return PathBuf::from(p);
    }
    let file = format!("{base}{}", env::consts::EXE_SUFFIX);
    for dir in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        if dir.is_absolute() && dir.join(&file).is_file() {
            return dir.join(&file);
        }
        if cfg!(windows) && base == "codex" && dir.is_absolute() {
            let p=dir.join("node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe");
            if p.is_file() {
                return p;
            }
        }
    }
    PathBuf::from(file)
}
fn git(repo: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()?;
    ensure!(
        out.status.success(),
        "Git failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(out.stdout)
}
fn ordinary(p: &Path) -> Result<fs::Metadata> {
    let m = fs::symlink_metadata(p)?;
    ensure!(
        !m.is_symlink() && (m.is_file() || m.is_dir()),
        "Unsupported filesystem entry {}",
        p.display()
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            m.file_attributes() & 0x400 == 0,
            "Reparse point refused: {}",
            p.display()
        );
    }
    Ok(m)
}
fn digest(root: &Path) -> Result<String> {
    fn scan(root: &Path, p: &Path, h: &mut Sha256) -> Result<()> {
        let m = ordinary(p)?;
        if m.is_dir() {
            let mut children = fs::read_dir(p)?
                .map(|e| e.map(|x| x.path()))
                .collect::<std::io::Result<Vec<_>>>()?;
            children.sort();
            for child in children {
                scan(root, &child, h)?;
            }
        } else {
            let path = p.strip_prefix(root)?.to_str().context("Non UTF-8 name")?;
            h.update((path.len() as u64).to_le_bytes());
            h.update(path);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                h.update(m.permissions().mode().to_le_bytes());
            }
            h.update(m.len().to_le_bytes());
            let size = std::io::copy(&mut File::open(p)?, h)?;
            ensure!(size == m.len(), "File changed while hashing");
        }
        Ok(())
    }
    let mut h = Sha256::new();
    scan(root, root, &mut h)?;
    Ok(format!("{:x}", h.finalize()))
}
#[derive(Serialize, Deserialize, Debug)]
struct Manifest {
    arm: motivation::Arm,
    trial_budget: usize,
    #[serde(default)]
    contract: Option<String>,
    goal: String,
    base: String,
    initial: String,
    policy: String,
}
fn create(repo: &Path, goal: &str, out: &Path) -> Result<()> {
    snapshot(repo, goal, out, None, 0)
}
fn snapshot(
    repo: &Path,
    goal: &str,
    out: &Path,
    contract: Option<String>,
    trial_budget: usize,
) -> Result<()> {
    let arm = motivation::Arm::configured()?;
    ensure!(!goal.trim().is_empty(), "Provide an objective");
    let repo = repo.canonicalize()?;
    ensure!(
        git(&repo, &["rev-parse", "--show-prefix"])?
            .iter()
            .all(u8::is_ascii_whitespace),
        "Select the Git root"
    );
    ensure!(
        git(
            &repo,
            &["status", "--porcelain", "--untracked-files=normal"]
        )?
        .is_empty(),
        "Use a clean checkout. Uncommitted changes are not included"
    );
    let base = String::from_utf8(git(&repo, &["rev-parse", "HEAD"])?)?
        .trim()
        .to_owned();
    let parent = out.parent().context("Run directory must be new")?;
    let par = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    }
    .canonicalize()?;
    ensure!(
        !par.starts_with(&repo),
        "Run directory must be outside the repository"
    );
    fs::create_dir(out).context("Use a new run directory under an existing parent")?;
    let tree = out.join("candidate");
    fs::create_dir(&tree)?;
    fs::create_dir(out.join("director"))?;
    for raw in git(&repo, &["ls-files", "-z"])?
        .split(|x| *x == 0)
        .filter(|x| !x.is_empty())
    {
        let rel = Path::new(std::str::from_utf8(raw)?);
        let mut src = repo.clone();
        for part in rel.components() {
            ensure!(
                matches!(part, std::path::Component::Normal(_)),
                "Invalid path"
            );
            src.push(part);
            ordinary(&src)?;
        }
        ensure!(src.is_file(), "Submodules require a separate checkout");
        let dst = tree.join(rel);
        fs::create_dir_all(dst.parent().unwrap())?;
        fs::copy(&src, &dst)?;
    }
    ensure!(
        git(
            &repo,
            &["status", "--porcelain", "--untracked-files=normal"]
        )?
        .is_empty()
            && String::from_utf8(git(&repo, &["rev-parse", "HEAD"])?)?.trim() == base,
        "Checkout moved during copy"
    );
    let m = Manifest {
        arm,
        trial_budget,
        contract,
        goal: goal.into(),
        base,
        initial: digest(&tree)?,
        policy: policy(),
    };
    fs::write(out.join("manifest.json"), serde_json::to_vec_pretty(&m)?)?;
    Ok(())
}

#[derive(Clone, Debug)]
struct Cursor {
    hint: String,
    role: String,
    index: usize,
    n: usize,
    id: usize,
}
struct Gate {
    process: Child,
    reader: BufReader<ChildStdout>,
    cursor: Cursor,
}
impl Drop for Gate {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
impl Gate {
    fn start(root: &Path) -> Result<Self> {
        let src = root.join("Gate.lean");
        if !src.exists() {
            File::create_new(&src)?.write_all(GATE.as_bytes())?
        }
        ensure!(
            ordinary(&src)?.is_file() && fs::read_to_string(&src)? == GATE,
            "Unexpected Lean gate"
        );
        let mut p = Command::new(exe("COORD_LEAN", "lean"))
            .current_dir(root)
            .env_remove("LEAN_PATH")
            .args(["-j1", "--run", "Gate.lean"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .context("Lean 4.19.0 missing. Set COORD_LEAN")?;
        let rd = BufReader::new(p.stdout.take().unwrap());
        let mut g = Self {
            process: p,
            reader: rd,
            cursor: Cursor {
                role: String::new(),
                hint: String::new(),
                index: 0,
                n: 0,
                id: 0,
            },
        };
        g.read(0)?;
        ensure!(g.cursor.role == "survey", "Unexpected Lean state");
        Ok(g)
    }
    fn read(&mut self, id: usize) -> Result<()> {
        let mut line = String::new();
        self.reader.read_line(&mut line)?;
        let fields = line.split_whitespace().collect::<Vec<_>>();
        ensure!(fields.len() == 5, "No valid Lean decision: {line}");
        self.cursor = Cursor {
            role: fields[0].to_owned(),
            hint: fields[4].to_owned(),
            index: fields[1].parse()?,
            n: fields[2].parse()?,
            id: fields[3].parse()?,
        };
        ensure!(self.cursor.id == id, "Unexpected Lean session");
        Ok(())
    }
    fn send(&mut self, e: &Record) -> Result<()> {
        ensure!(
            e.hint == self.cursor.hint
                && e.id == self.cursor.id + 1
                && e.role == self.cursor.role
                && e.digest.len() == 64
                && e.digest.bytes().all(|c| c.is_ascii_hexdigit()),
            "Malformed event"
        );
        validate(&e.role, &e.reply)?;
        let pipe = self.process.stdin.as_mut().unwrap();
        writeln!(
            pipe,
            "{} {} {} {} {}",
            e.id,
            e.role,
            e.reply.outcome,
            e.digest,
            e.reply.goals.len()
        )?;
        pipe.flush()?;
        self.read(e.id)
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Reply {
    outcome: String,
    report: String,
    #[serde(default)]
    goals: Vec<String>,
}
#[derive(Serialize, Deserialize, Debug)]
struct Record {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    coaching: Option<motivation::Decision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    assignment: Option<swarm::Assignment>,
    hint: String,
    id: usize,
    role: String,
    index: usize,
    digest: String,
    previous: String,
    reply: Reply,
}
fn choices(role: &str) -> &'static [&'static str] {
    match role {
        "survey" => &["ready", "blocked", "needs_user"],
        "plan" => &["plan", "blocked", "needs_user"],
        "direct" => &["redirect", "blocked", "needs_user"],
        "build" => &["built", "progress", "blocked", "needs_user"],
        "review" => &[
            "pass",
            "revise",
            "narrow",
            "planning",
            "assumption",
            "overbuilt",
            "paperwork",
            "blocked",
            "needs_user",
        ],
        "audit" => &["pass", "gap", "blocked", "needs_user"],
        _ => &[],
    }
}
fn validate(role: &str, r: &Reply) -> Result<()> {
    ensure!(
        choices(role).contains(&r.outcome.as_str()) && !r.report.trim().is_empty(),
        "Invalid verdict or missing evidence"
    );
    ensure!(
        r.goals.iter().all(|g| !g.trim().is_empty()),
        "Empty obligation"
    );
    match r.outcome.as_str() {
        "ready" => (),
        "plan" => ensure!(!r.goals.is_empty(), "Missing plan"),
        "gap" => ensure!(r.goals.len() == 1, "Specify one new obligation"),
        _ => ensure!(r.goals.is_empty(), "Goals not allowed for this action"),
    }
    Ok(())
}
fn schema(role: &str) -> Value {
    let mut spec = json!({"type":"object","properties":{
        "outcome":{"type":"string","enum":choices(role)},"report":{"type":"string"}
    },"required":["outcome","report"],"additionalProperties":false});
    if matches!(role, "survey" | "plan" | "audit") {
        spec["properties"]["goals"] = json!({"type":"array","items":{"type":"string"}});
        spec["required"] = json!(["outcome", "report", "goals"]);
    }
    spec
}
fn metrics(records: &[Record]) -> Value {
    let count = |roles: &[&str]| {
        records
            .iter()
            .filter(|r| roles.contains(&r.role.as_str()))
            .count()
    };
    json!({"management_calls":count(&["plan","direct"]),"verification_calls":count(&["review","audit"]),
    "inline_corrections":records.windows(2).filter(|p|p[1].role=="build"&&matches!(p[0].role.as_str(),"review"|"audit")).count(),
    "continuations":records.iter().filter(|r|r.hint=="continue").count()})
}
fn dispatch(root: &Path, c: &Cursor, request: String) -> Result<Reply> {
    dispatch_json(root, c, request, schema(&c.role))
}
fn dispatch_json<T: serde::de::DeserializeOwned>(
    root: &Path,
    c: &Cursor,
    request: String,
    spec: Value,
) -> Result<T> {
    let id = c.id + 1;
    let schema_path = root.join(format!("schema-{id}.json"));
    fs::write(&schema_path, serde_json::to_vec(&spec)?)?;
    let mut cmd = Command::new(exe("COORD_CODEX", "codex"));
    let management = matches!(c.role.as_str(), "plan" | "direct");
    let cwd = root.join(if management { "director" } else { "candidate" });
    let attempt = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let output = root.join(format!("reply-{id}-{attempt}.json"));
    let log = root.join(format!("session-{id}-{attempt}.log"));
    let seconds = env::var("COORD_TIMEOUT")
        .unwrap_or_else(|_| "1800".into())
        .parse::<u64>()?;
    let sandbox = if c.role == "build" {
        "workspace-write"
    } else {
        "read-only"
    };
    cmd.current_dir(&cwd).args([
        "exec",
        "--ephemeral",
        "--skip-git-repo-check",
        "--sandbox",
        sandbox,
        "-c",
        "approval_policy=\"never\"",
        "-c",
        "web_search=\"disabled\"",
        "-c",
        "sandbox_workspace_write.network_access=false",
        "--color",
        "never",
    ]);
    for key in [
        "apps",
        "plugins",
        "multi_agent",
        "browser_use",
        "computer_use",
        "request_permissions_tool",
        "image_generation",
        "memories",
    ] {
        cmd.args(["--disable", key]);
    }
    if management {
        cmd.args(["--disable", "shell_tool"]);
    }
    let mut p = cmd
        .arg("--output-schema")
        .arg(schema_path)
        .arg("--output-last-message")
        .arg(&output)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(File::create_new(&log)?)
        .spawn()
        .context("Cannot start Codex. Set COORD_CODEX to its executable")?;
    let sending = p.stdin.take().unwrap().write_all(request.as_bytes());
    let status = match p.wait_timeout(Duration::from_secs(seconds))? {
        Some(s) => s,
        None => {
            let _ = p.kill();
            let _ = p.wait();
            bail!(
                "Session timed out. Inspect {} and verify that any child commands ended.",
                log.display()
            )
        }
    };
    ensure!(
        status.success(),
        "Codex returned {status}. See {}",
        log.display()
    );
    sending?;
    Ok(serde_json::from_slice(&fs::read(output)?)?)
}

fn run_loop(
    root: &Path,
    budget: usize,
    call: impl FnMut(&Path, &Cursor, String) -> Result<Reply>,
) -> Result<String> {
    run_inner(root, budget, call, None)
}

fn run_inner(
    root: &Path,
    budget: usize,
    call: impl FnMut(&Path, &Cursor, String) -> Result<Reply>,
    swarm: Option<&mut swarm::Swarm>,
) -> Result<String> {
    Ok(execute(root, budget, call, swarm, false)?.status)
}

fn execute(
    root: &Path,
    budget: usize,
    mut call: impl FnMut(&Path, &Cursor, String) -> Result<Reply>,
    mut swarm: Option<&mut swarm::Swarm>,
    comparing: bool,
) -> Result<motivation::Trial> {
    let root = root.canonicalize()?;
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("lock"))?;
    lock.try_lock()
        .context("Another controller owns this run")?;
    let manifest = fs::read(root.join("manifest.json"))?;
    let m: Manifest = serde_json::from_slice(&manifest)?;
    ensure!(m.policy == policy(), "Controller version mismatch");
    ensure!(
        budget == 0 || m.contract.as_deref() == swarm.as_ref().map(|x| x.hash.as_str()),
        "Use swarm-resume with the original trusted plan for a swarm"
    );
    if swarm.is_some() && budget > 0 {
        let started = root.join("trial-started");
        if started.try_exists()? {
            fs::write(root.join("trial-resumed"), b"not a single-budget trial")?;
        } else {
            File::create_new(started)?.write_all(b"single invocation")?;
        }
    }
    if comparing {
        ensure!(
            root.join("trial-started").is_file() && !root.join("trial-resumed").try_exists()?,
            "Compare only single-invocation swarm runs"
        );
    }
    let mut previous = sha(&manifest);
    let tree = root.join("candidate");
    let mut gate = Gate::start(&root)?;
    let mut records: Vec<Record> = Vec::new();
    let mut goals: Vec<String> = Vec::new();
    let mut remaining = budget;
    let mut expected = m.initial.clone();
    let mut replaying = true;
    loop {
        let c = gate.cursor.clone();
        let next = root.join(format!("event-{:06}.json", c.id + 1));
        let raw = if replaying && next.try_exists()? {
            fs::read(&next)?
        } else {
            replaying = false;
            ensure!(
                digest(&tree)? == expected,
                "Candidate changed outside an accepted session. Evidence invalidated. Preserve it and start a new run"
            );
            ensure!(goals.len() == c.n, "Goal count mismatch");
            if c.role == "done"
                || c.role == "blocked"
                || (remaining == 0 && !swarm.as_ref().is_some_and(|s| s.pending()))
            {
                if c.role == "done" {
                    motivation::flow(&records, goals.len(), true)?;
                }
                let status = if c.role == "done" && m.contract.is_some() {
                    if let Some(s) = swarm.as_mut() {
                        s.release(&root, &m, &records, &goals, &previous)?;
                        "released"
                    } else if swarm::released(&root, &expected, &previous)? {
                        "released"
                    } else {
                        "audited"
                    }
                } else if matches!(c.role.as_str(), "done" | "blocked") {
                    c.role.as_str()
                } else {
                    "paused"
                };
                let cohort = if comparing {
                    swarm::cohort(&root, &m)?
                } else {
                    goals.len()
                };
                let delivery =
                    motivation::flow(&records, cohort, matches!(status, "released" | "done"))?;
                if !comparing {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(
                            &json!({"prompt_arm":m.arm,"delivery":delivery,"management":metrics(&records),"release":(status=="released").then(||root.join("release")),"next_cue":c.hint,"status":status,"phase":c.role,"sessions":c.id,"objective":m.goal,"obligations":goals,"candidate":tree,"base":m.base,"digest":expected,"record_hash":previous,"last_report":records.last().map(|r|&r.reply.report)})
                        )?
                    );
                }
                return Ok(motivation::Trial {
                    manifest: m,
                    status: status.into(),
                    sessions: records.len(),
                    delivery,
                });
            }
            eprintln!(
                "Session {} | {} | {} | obligation {}/{}",
                c.id + 1,
                c.role,
                c.hint,
                (c.index + 1).min(c.n),
                c.n
            );
            let (reply, assignment) = if let Some(s) = swarm.as_mut() {
                s.advance(swarm::Turn {
                    root: &root,
                    m: &m,
                    c: &c,
                    records: &records,
                    goals: &goals,
                    remaining: &mut remaining,
                })?
            } else {
                remaining -= 1;
                (call(&root, &c, prompt(&m, &c, &records, &goals)?)?, None)
            };
            validate(&c.role, &reply)?;
            let after = digest(&tree)?;
            ensure!(
                after == expected || c.role == "build",
                "Read-only candidate changed. Review invalidated"
            );
            let event = Record {
                coaching: motivation::select(m.arm, &c, &records),
                assignment,
                hint: c.hint.clone(),
                id: c.id + 1,
                role: c.role.clone(),
                index: c.index,
                digest: after,
                previous: previous.clone(),
                reply,
            };
            serde_json::to_vec_pretty(&event)?
        };
        let event: Record = serde_json::from_slice(&raw)?;
        ensure!(
            event.previous == previous && event.index == c.index,
            "Transcript mismatch"
        );
        ensure!(
            event.digest == expected || c.role == "build",
            "Unexpected candidate revision"
        );
        ensure!(
            event.coaching == motivation::select(m.arm, &c, &records),
            "Message policy mismatch"
        );
        if !event.reply.goals.is_empty() {
            let mut seen = std::collections::BTreeSet::new();
            for g in goals.iter().chain(&event.reply.goals) {
                ensure!(
                    seen.insert(g.split_whitespace().collect::<Vec<_>>().join(" ")),
                    "Duplicate outcome would inflate coverage"
                );
            }
        }
        gate.send(&event)?;
        if !replaying {
            let mut f = File::create_new(next)?;
            f.write_all(&raw)?;
            f.sync_all()?;
        }
        previous = sha(&raw);
        expected = event.digest.clone();
        goals.extend(event.reply.goals.iter().cloned());
        records.push(event);
    }
}
fn demo() -> Result<()> {
    let dir = env::temp_dir().join(format!(
        "coord-demo-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&dir)?;
    let mut gate = Gate::start(&dir)?;
    let m = Manifest {
        arm: motivation::Arm::configured()?,
        trial_budget: 0,
        contract: None,
        goal: "Import a complete order history, even after a restart.".into(),
        base: String::new(),
        initial: String::new(),
        policy: policy(),
    };
    let mut history = Vec::new();
    let mut goals = Vec::new();
    println!("Offline example. Scripted findings, actual policy and messages.");
    for (expected, outcome, report, rev) in [
        (
            "survey",
            "ready",
            "A restart currently duplicates orders.",
            0,
        ),
        ("build", "built", "Import works on a single page.", 1),
        (
            "review",
            "narrow",
            "After page two a restart duplicates order 41.",
            1,
        ),
        ("build", "built", "Page counters now persist.", 2),
        (
            "review",
            "narrow",
            "Restarting between save and page advance still duplicates order 41.",
            2,
        ),
        (
            "direct",
            "redirect",
            "Trace one order through the interruption. What must survive together?",
            2,
        ),
        ("build", "built", "Saved progress atomically.", 3),
        (
            "review",
            "pass",
            "Order 41 appears once across both interruptions.",
            3,
        ),
        (
            "audit",
            "pass",
            "All records match the original history.",
            3,
        ),
    ] {
        let c = gate.cursor.clone();
        ensure!(c.role == expected, "Unexpected role {}", c.role);
        let message = prompt(&m, &c, &history, &goals)?;
        println!(
            "\n{} [{}] {}\n> {}",
            c.role,
            c.hint,
            message.lines().next().unwrap_or_default(),
            report
        );
        let added = if expected == "survey" {
            vec!["Every order appears exactly once across restarts.".to_owned()]
        } else {
            vec![]
        };
        goals.extend(added.clone());
        let event = Record {
            coaching: motivation::select(m.arm, &c, &history),
            assignment: None,
            hint: c.hint,
            id: c.id + 1,
            role: c.role,
            index: c.index,
            digest: sha(format!("mock-{rev}")),
            previous: String::new(),
            reply: Reply {
                outcome: outcome.into(),
                report: report.into(),
                goals: added,
            },
        };
        gate.send(&event)?;
        history.push(event);
    }
    ensure!(gate.cursor.role == "done", "Demo incomplete");
    println!("\nDemo finished. {}", metrics(&history));
    drop(gate);
    fs::remove_file(dir.join("Gate.lean"))?;
    fs::remove_dir(dir)?;
    Ok(())
}
fn check() -> Result<()> {
    let root = env::temp_dir().join(format!(
        "coord-check-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir(&root)?;
    let mut gate = Gate::start(&root)?;
    for (i, (role, outcome)) in [
        ("survey", "ready"),
        ("build", "built"),
        ("review", "pass"),
        ("audit", "pass"),
    ]
    .iter()
    .enumerate()
    {
        gate.send(&Record {
            coaching: None,
            assignment: None,
            hint: gate.cursor.hint.clone(),
            id: i + 1,
            role: role.to_string(),
            index: 0,
            digest: sha("check"),
            previous: String::new(),
            reply: Reply {
                outcome: outcome.to_string(),
                report: "protocol smoke test".into(),
                goals: if *role == "survey" {
                    vec!["test".into()]
                } else {
                    vec![]
                },
            },
        })?;
    }
    ensure!(gate.cursor.role == "done", "Gate not ready");
    drop(gate);
    fs::remove_file(root.join("Gate.lean"))?;
    fs::remove_dir(root)?;
    let v = Command::new(exe("COORD_CODEX", "codex"))
        .arg("--version")
        .output()?;
    ensure!(v.status.success(), "Codex unavailable");
    println!(
        "Lean gate OK. {}No model call made.",
        String::from_utf8_lossy(&v.stdout)
    );
    Ok(())
}
fn main() -> Result<()> {
    let a: Vec<String> = env::args().skip(1).collect();
    let limit = |n| -> Result<usize> {
        let v = a
            .get(n)
            .map(|s: &String| s.parse())
            .transpose()?
            .unwrap_or(32);
        ensure!(v > 0, "Use a positive budget");
        Ok(v)
    };
    let state = match a.first().map(|s| s.as_str()) {
        Some("check") => return check(),
        Some("compare") => return motivation::compare(&a[1..]),
        Some("discover") if (4..=5).contains(&a.len()) => {
            return swarm::discover(
                Path::new(&a[1]),
                &a[2],
                Path::new(&a[3]),
                a.get(4).map(Path::new),
            );
        }
        Some("swarm" | "swarm-resume") if (4..=5).contains(&a.len()) => swarm::start(
            Path::new(&a[1]),
            Path::new(&a[2]),
            Path::new(&a[3]),
            limit(4)?,
            a[0] == "swarm-resume",
            dispatch,
        )?,
        Some("swarm-demo") if a.len() == 2 => return swarm::demo(Path::new(&a[1]), 0, false),
        Some("bench") if (2..=3).contains(&a.len()) => {
            return swarm::demo(
                Path::new(&a[1]),
                a.get(2).map(|n| n.parse()).transpose()?.unwrap_or(10000),
                true,
            );
        }
        Some("demo") => return demo(),
        Some("run") if (4..=5).contains(&a.len()) => {
            let n = limit(4)?;
            let r = Path::new(&a[3]);
            create(Path::new(&a[1]), &a[2], r)?;
            run_loop(r, n, dispatch)?
        }
        Some("resume") if (2..=3).contains(&a.len()) => {
            run_loop(Path::new(&a[1]), limit(2)?, dispatch)?
        }
        Some("status") if a.len() == 2 => run_loop(Path::new(&a[1]), 0, dispatch)?,
        _ => {
            println!("{HELP}");
            return Ok(());
        }
    };
    if state == "blocked" {
        std::process::exit(2)
    }
    if state == "paused" && a[0] != "status" {
        std::process::exit(3)
    }
    Ok(())
}
