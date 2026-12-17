use super::*;
fn scratch() -> Result<PathBuf> {
    let root = env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join(format!("swarm-tests-{}", unique()?));
    fs::create_dir_all(&root)?;
    Ok(root)
}
#[test]
fn plan_rejects_unsafe_or_unreachable_work() -> Result<()> {
    let p = example::plan(2)?;
    let mut reversed = p.clone();
    reversed.goals.reverse();
    reversed.validate()?;
    assert_eq!(reversed.goals[2].id, "cli");
    for path in [
        "",
        "../src",
        "/tmp",
        "a\\b",
        "C:/root",
        ".git/config",
        "docs/../outside",
        "d/.GiT/config",
        "a/",
    ] {
        let mut q = p.clone();
        q.goals[0].owns = vec![path.to_owned()];
        assert!(q.validate().is_err(), "{path}");
    }
    let mut cycle = p.clone();
    cycle.goals[0].needs = vec!["cli".into()];
    assert!(cycle.validate().is_err());
    let mut none = p.clone();
    none.people.clear();
    assert!(none.validate().is_err());
    let mut duplicate = p.clone();
    duplicate.people.push(p.people[0].clone());
    assert!(duplicate.validate().is_err());
    let mut empty = p;
    empty.smoke.clear();
    assert!(empty.validate().is_err());
    Ok(())
}

#[test]
fn lean_allocation_and_release() -> Result<()> {
    let root = scratch()?;
    let mut policy = Policy::open(&root)?;
    let mut batch = json!({"start":0,"limit":2,"jobs":[
        {"id":0,"skill":"x","owns":["src/"],"needs":[]},
        {"id":1,"skill":"x","owns":["docs/"],"needs":[]}],
        "agents":[{"id":0,"skills":["x"],"cost":1,"wins":0,"losses":3},
                  {"id":1,"skills":["x"],"cost":1,"wins":4,"losses":0}]});
    let picks: Vec<Pick> = policy.query(json!({"batch":batch}))?;
    assert_eq!(picks.len(), 2);
    assert_eq!(picks[0].agent, 1);
    assert_eq!(picks[1].agent, 0);
    for (field, value) in [
        ("owns", json!(["src/nested/"])),
        ("needs", json!([0])),
        ("skill", json!("y")),
    ] {
        let mut conflict = batch.clone();
        conflict["jobs"][1][field] = value;
        assert_eq!(
            policy.query::<Vec<Pick>>(json!({"batch":conflict}))?.len(),
            1
        );
    }
    batch["limit"] = json!(0);
    assert!(
        policy
            .query::<Vec<Pick>>(json!({"batch":batch}))?
            .is_empty()
    );
    let e = json!({"base":"a","head":"a","candidate":"b","artifact":"b","audit":"b","integration":"b","smoke":"b",
        "required":2,"reviewed":3,"targets":0,"measures":[],"checks":[{"goal":0,"digest":"b","passed":true},{"goal":1,"digest":"b","passed":true}]});
    assert!(policy.query::<bool>(json!({"release":e}))?);
    let mut ratio = e.clone();
    ratio["targets"] = json!(1);
    assert!(!policy.query::<bool>(json!({"release":ratio}))?);
    ratio["measures"] =
        json!([{"higher":true,"baseline":2,"observed":1999,"factor":1000,"digest":"b"}]);
    assert!(!policy.query::<bool>(json!({"release":ratio}))?);
    ratio["measures"][0]["observed"] = json!(2000);
    assert!(policy.query::<bool>(json!({"release":ratio}))?);
    ratio["measures"][0]["digest"] = json!("old");
    assert!(!policy.query::<bool>(json!({"release":ratio}))?);
    for key in [
        "head",
        "candidate",
        "artifact",
        "audit",
        "integration",
        "smoke",
    ] {
        let mut bad = e.clone();
        bad[key] = json!("stale");
        assert!(!policy.query::<bool>(json!({"release":bad}))?);
    }
    for (key, value) in [
        ("goal", json!(0)),
        ("passed", json!(false)),
        ("digest", json!("a")),
    ] {
        let mut bad = e.clone();
        bad["checks"][1][key] = value;
        assert!(!policy.query::<bool>(json!({"release":bad}))?);
    }
    Ok(())
}

#[test]
fn scope_and_stale_changes() -> Result<()> {
    let r = scratch()?;
    let tree = r.join("tree");
    let dir = r.join("worker");
    fs::create_dir(&tree)?;
    fs::create_dir(&dir)?;
    fs::write(tree.join("a"), "hello")?;
    let before = inventory(&tree)?;
    let work = dir.join("candidate");
    duplicate(&tree, &work, &before)?;
    fs::write(work.join("a"), "new")?;
    let after = inventory(&work)?;
    assert!(changed(&before, &after, &["another".into()]).is_err());
    let files = changed(&before, &after, &["a".into()])?;
    let assignment = Assignment {
        worker: "w".into(),
        wave: "w".into(),
        width: 1,
        skill: "x".into(),
        base: digest(&tree)?,
        changed: files,
    };
    let p = Proposal {
        index: 0,
        assignment,
        dir,
        reply: Reply {
            outcome: "built".into(),
            report: "ok".into(),
            goals: vec![],
        },
        before,
        after,
    };
    fs::write(tree.join("a"), "third")?;
    assert!(p.integrate(&tree, 0).is_err());
    assert_eq!(fs::read_to_string(tree.join("a"))?, "third");
    Ok(())
}

#[test]
fn real_gate_pause_resume_and_artifact_integrity() -> Result<()> {
    let r = scratch()?;
    let repo = r.join("repo");
    fs::create_dir(&repo)?;
    git(&repo, &["init", "-q"])?;
    git(
        &repo,
        &[
            "-c",
            "user.name=Example",
            "-c",
            "user.email=local@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-qm",
            "start",
        ],
    )?;
    let f = r.join("contract.json");
    let mut plan = example::plan(2)?;
    plan.targets.push(Target {
        name: "fixture count".into(),
        higher: true,
        factor: 2,
        measure: vec![
            plan.smoke[0].clone(),
            "-B".into(),
            "-c".into(),
            "import os; print(1+int(os.path.exists('orders.py')))".into(),
        ],
    });
    write(&f, &plan)?;
    let run = r.join("run");
    assert_eq!(
        start(&repo, &f, &run, 3, false, example::fixture_call)?,
        "paused"
    );
    assert!(!run.join("release").exists());
    assert!(run_loop(&run, 3, |_, _, _| unreachable!()).is_err());
    let other = r.join("other.json");
    write(&other, &example::plan(1)?)?;
    assert!(start(&repo, &other, &run, 20, true, example::fixture_call).is_err());
    assert_eq!(
        start(&repo, &f, &run, 20, true, example::fixture_call)?,
        "released"
    );
    let gap: Record = serde_json::from_slice(&fs::read(run.join("event-000008.json"))?)?;
    assert_eq!(gap.reply.outcome, "gap");
    assert!(gap.reply.report.contains("smoke failed"));
    assert!(git(&repo, &["status", "--porcelain"])?.is_empty());
    assert_eq!(run_loop(&run, 0, |_, _, _| unreachable!())?, "released");
    fs::write(run.join("release/source/app.py"), "changed")?;
    assert!(run_loop(&run, 0, |_, _, _| unreachable!()).is_err());
    Ok(())
}

#[test]
fn history_counts_pairs_once_per_commit() {
    let edges = co_changes(b"\x1e\0a/foo\0a/bar\0b/foo\0\x1e\0b/doc\0a/bar\0");
    assert_eq!(edges, json!([[["a", "b"], 2]]));
}
