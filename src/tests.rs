use super::*;

fn reply(outcome: &str, goals: &[&str]) -> Reply {
    Reply {
        outcome: outcome.into(),
        report: "fixture report".into(),
        goals: goals.iter().map(|s| s.to_string()).collect(),
    }
}
fn fixture() -> Result<PathBuf> {
    let parent = env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let r = parent.join(format!(
        "coord-fixture-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    fs::create_dir_all(&r)?;
    let repo = r.join("source");
    fs::create_dir(&repo)?;
    git(&repo, &["init", "-q"])?;
    fs::write(repo.join("value"), "initial")?;
    git(&repo, &["add", "value"])?;
    git(
        &repo,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            "fixture",
        ],
    )?;
    create(&repo, "Deliver integrated Z", &r.join("run"))?;
    Ok(r)
}
#[test]
fn end_to_end() -> Result<()> {
    let r = fixture()?;
    let root = r.join("run");
    let mut revised = false;
    let mut gap = false;
    let mut review_count = 0;
    let mut simulate = |dir: &Path, c: &Cursor, msg: String| -> Result<Reply> {
        assert!(msg.contains("Deliver integrated Z"));
        let ans = match c.role.as_str() {
            "survey" => reply("ready", &[]),
            "plan" => reply("plan", &["first", "second"]),
            "build" => {
                fs::write(dir.join("candidate/value"), c.id.to_string())?;
                reply("built", &[])
            }
            "review" => {
                review_count += 1;
                if !revised && c.index == 1 {
                    revised = true;
                    reply("revise", &[])
                } else {
                    reply("pass", &[])
                }
            }
            "direct" => reply("redirect", &[]),
            "audit" => {
                if !gap {
                    gap = true;
                    reply("gap", &["missing interface"])
                } else {
                    reply("pass", &[])
                }
            }
            _ => bail!("bad role"),
        };
        Ok(ans)
    };
    assert_eq!(run_loop(&root, 3, &mut simulate)?, "paused");
    assert_eq!(run_loop(&root, 30, &mut simulate)?, "done");
    assert_eq!(review_count, 7);
    assert_eq!(fs::read_to_string(r.join("source/value"))?, "initial");
    fs::write(root.join("candidate/value"), "changed")?;
    assert!(
        run_loop(&root, 0, |_, _, _| unreachable!())
            .unwrap_err()
            .to_string()
            .contains("changed outside")
    );
    Ok(())
}
#[test]
fn gates() -> Result<()> {
    let r = fixture()?;
    let root = r.join("run");
    assert!(validate("plan", &reply("pass", &[])).is_err());
    assert!(validate("audit", &reply("gap", &[])).is_err());
    assert!(validate("build", &reply("pass", &[])).is_err());
    assert!(validate("direct", &reply("built", &[])).is_err());
    let mut gate = Gate::start(&root)?;
    let fake = Record {
        coaching: None,
        assignment: None,
        hint: "define".into(),
        id: 1,
        role: "audit".into(),
        index: 0,
        digest: sha("x"),
        previous: "".into(),
        reply: reply("pass", &[]),
    };
    assert!(gate.send(&fake).is_err());
    drop(gate);
    let result = run_loop(&root, 8, |_, c, _| {
        Ok(match c.id {
            0 => reply("ready", &[]),
            1 => reply("plan", &["capability"]),
            2 => reply("built", &[]),
            3 => reply("blocked", &[]),
            4 => reply("redirect", &[]),
            5 | 6 => reply("pass", &[]),
            _ => unreachable!(),
        })
    })?;
    assert_eq!(result, "done");
    let path = root.join("event-000002.json");
    let mut e: Record = serde_json::from_slice(&fs::read(&path)?)?;
    e.reply.report = "modified".into();
    fs::write(path, serde_json::to_vec(&e)?)?;
    assert!(
        run_loop(&root, 0, |_, _, _| unreachable!())
            .unwrap_err()
            .to_string()
            .contains("Transcript mismatch")
    );
    Ok(())
}
#[test]
fn no_director_writes() -> Result<()> {
    let root = fixture()?.join("run");
    let err = run_loop(&root, 2, |p, c, _| {
        if c.role == "survey" {
            Ok(reply("ready", &[]))
        } else {
            fs::write(p.join("candidate/value"), "forbidden")?;
            Ok(reply("plan", &["x"]))
        }
    })
    .unwrap_err();
    assert!(err.to_string().contains("Read-only candidate changed"));
    Ok(())
}
#[test]
fn escalation() -> Result<()> {
    let root = fixture()?.join("run");
    let state = run_loop(&root, 8, |_, c, _| {
        Ok(if c.role == "direct" {
            reply("redirect", &[])
        } else {
            reply("blocked", &[])
        })
    })?;
    assert_eq!(state, "blocked");
    Ok(())
}
#[test]
fn quiet_progress_and_no_extra_planning() -> Result<()> {
    let root = fixture()?.join("run");
    let mut calls = Vec::new();
    let end = run_loop(&root, 6, |p, c, msg| {
        calls.push(c.role.clone());
        Ok(match c.id {
            0 => reply(
                "ready",
                &["Restore exactly one shipment, including retries"],
            ),
            1 => {
                assert!(msg.contains("Restore exactly one shipment"));
                fs::write(p.join("candidate/value"), "useful change")?;
                reply("progress", &[])
            }
            2 => {
                assert_eq!(c.hint, "continue");
                reply("built", &[])
            }
            3 | 4 => reply("pass", &[]),
            _ => unreachable!(),
        })
    })?;
    assert_eq!(end, "done");
    assert_eq!(calls, ["survey", "build", "build", "review", "audit"]);
    Ok(())
}

#[test]
fn one_correction_then_diagnose_then_stop() -> Result<()> {
    let root = fixture()?.join("run");
    let mut directors = 0;
    let status = run_loop(&root, 16, |_, c, msg| {
        Ok(match c.role.as_str() {
            "survey" => reply("ready", &["Handle all suppliers"]),
            "build" => {
                if c.hint == "narrow" {
                    assert!(msg.contains("every other team"));
                    assert!(msg.contains("supplier B cannot ship"));
                }
                if c.hint == "redirect" {
                    assert!(msg.contains("Trace the selected supplier"));
                }
                reply("built", &[])
            }
            "review" => Reply {
                report: "supplier B cannot ship".into(),
                ..reply("narrow", &[])
            },
            "direct" => {
                directors += 1;
                assert_eq!(c.id, 5);
                Reply {
                    report: "Trace the selected supplier".into(),
                    ..reply("redirect", &[])
                }
            }
            _ => unreachable!(),
        })
    })?;
    assert_eq!(directors, 1);
    assert_eq!(status, "blocked");
    Ok(())
}

#[test]
fn hard_limit_never_goes_to_a_director() -> Result<()> {
    let root = fixture()?.join("run");
    assert_eq!(
        run_loop(&root, 3, |_, c, _| {
            assert_eq!(c.id, 0);
            Ok(reply("needs_user", &[]))
        })?,
        "blocked"
    );
    Ok(())
}

#[test]
fn distinct_assignments_and_compact_response_schema() -> Result<()> {
    let m = Manifest {
        arm: motivation::Arm::Both,
        trial_budget: 0,
        contract: None,
        goal: "Persist all jobs".into(),
        base: String::new(),
        initial: String::new(),
        policy: policy(),
    };
    let mut outputs = std::collections::HashSet::new();
    for hint in [
        "narrow",
        "planning",
        "paperwork",
        "assumption",
        "overbuilt",
        "stalled",
        "gap",
        "own",
    ] {
        let c = Cursor {
            hint: hint.into(),
            role: "build".into(),
            index: 0,
            n: 2,
            id: 3,
        };
        let msg = prompt(
            &m,
            &c,
            &[],
            &["Recover queue".into(), "Unrelated task".into()],
        )?;
        assert!(msg.contains("Recover queue") && !msg.contains("Unrelated task"));
        assert!(outputs.insert(msg));
    }
    for role in ["build", "direct", "review"] {
        assert_eq!(schema(role)["required"], json!(["outcome", "report"]));
    }
    Ok(())
}

#[test]
fn learn_from_previous_fix_without_skipping_any_review() -> Result<()> {
    let root = fixture()?.join("run");
    let mut log = vec![];
    let result = run_loop(&root, 16, |_, c, _| {
        log.push((c.role.clone(), c.index));
        Ok(match c.id {
            0 => reply("ready", &["first", "second"]),
            1 | 2 | 4 | 7 | 10 => reply("built", &[]),
            3 | 6 | 9 => reply("assumption", &[]),
            5 | 8 | 11 | 12 | 13 => reply("pass", &[]),
            _ => unreachable!(),
        })
    })?;
    assert_eq!(result, "done");
    assert!(!log.iter().any(|(r, _)| r == "direct"));
    assert_eq!(log[4], ("build".into(), 0));
    assert_eq!(&log[11..13], &[("review".into(), 0), ("review".into(), 1)]);
    Ok(())
}

#[test]
fn altered_coaching_is_rejected_on_replay() -> Result<()> {
    let root = fixture()?.join("run");
    assert_eq!(
        run_loop(&root, 2, |_, c, _| {
            Ok(if c.role == "survey" {
                reply("ready", &["Persist the queue"])
            } else {
                reply("built", &[])
            })
        })?,
        "paused"
    );
    let path = root.join("event-000002.json");
    let mut event: Value = serde_json::from_slice(&fs::read(&path)?)?;
    assert!(event["coaching"].is_object());
    event["coaching"] = Value::Null;
    fs::write(path, serde_json::to_vec(&event)?)?;
    let err = run_loop(&root, 0, |_, _, _| unreachable!()).unwrap_err();
    assert!(err.to_string().contains("Message policy mismatch"));
    Ok(())
}
