use super::*;

const APP: &str =
    "from orders import incoming\nfrom recovery import recover\nprint(*recover(incoming))\n";
pub(super) fn fixture_call(dir: &Path, c: &Cursor, _: String) -> Result<Reply> {
    let tree = dir.join("candidate");
    let (outcome, report) = match c.role.as_str() {
        "survey" => ("ready", "The CLI has no working recovery path."),
        "build" => {
            let (path, body) = match c.index {
                0 => ("orders.py", "incoming = [41, 42, 41]\n"),
                1 => (
                    "recovery.py",
                    "def recover(ids):\n    return list(dict.fromkeys(ids))\n",
                ),
                // All local contracts pass. The application has wired up the wrong result.
                2 => (
                    "app.py",
                    "from orders import incoming\nfrom recovery import recover\nprint(*incoming)\n",
                ),
                _ => ("app.py", APP),
            };
            fs::write(tree.join(path), body)?;
            ("built", "Implemented and exercised the assigned component.")
        }
        "audit" | "review" => (
            "pass",
            "Scripted reviewer passes. The mandatory host checks still decide.",
        ),
        _ => bail!("Unexpected role {}", c.role),
    };
    Ok(Reply {
        outcome: outcome.into(),
        report: report.into(),
        goals: vec![],
    })
}

pub(super) fn plan(width: usize) -> Result<Plan> {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let py = |code: &str| json!([python, "-B", "-c", code]);
    Ok(serde_json::from_value(json!({
        "z":"A restarted import prints 41 42 exactly once and in order.",
        "parallel":width,
        "people":[
            {"name":"data","skills":["ingestion"],"brief":"Trace the source records.","cost":1},
            {"name":"state","skills":["recovery"],"brief":"Preserve order on replay.","cost":1},
            {"name":"product","skills":["integration"],"brief":"Follow the actual CLI user journey.","cost":1}
        ],
        "goals":[
            {"id":"feed","skill":"ingestion","owns":["orders.py"],"outcome":"Expose the interrupted feed as orders.incoming.", "check":py("from orders import incoming; assert incoming == [41,42,41]")},
            {"id":"restore","skill":"recovery","owns":["recovery.py"],"outcome":"Preserve each ID on first occurrence with recovery.recover.", "check":py("from recovery import recover; assert recover([7,3,7]) == [7,3]")},
            {"id":"cli","skill":"integration","owns":["app.py"],"needs":["feed","restore"],"outcome":"Run the importer using python app.py.", "check":[python,"-B","app.py"]}
        ],
        "integration":py("from orders import incoming; from recovery import recover; assert recover(incoming)==[41,42]"),
        "smoke":py("import subprocess,sys; assert subprocess.check_output([sys.executable,'-B','app.py']).split()==[b'41',b'42']"),
        "research":[{"source":"https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue","finding":"Run checks against combined changes.","transfer":"Exercise the CLI after both producers land."}]
    }))?)
}

pub fn demo(root: &Path, lines: usize, compare: bool) -> Result<()> {
    ensure!(
        lines <= 10_000_000,
        "Maximum fixture size is ten million lines"
    );
    fs::create_dir(root)?;
    let root = root.canonicalize()?;
    let repo = root.join("repo");
    fs::create_dir(&repo)?;
    git(&repo, &["init", "-q"])?;
    fs::write(repo.join("app.py"), "print('TODO')\n")?;
    for i in 0..lines.div_ceil(10000) {
        let mut file =
            std::io::BufWriter::new(File::create_new(repo.join(format!("catalog_{i:04}.py")))?);
        for j in 0..(lines - i * 10000).min(10000) {
            writeln!(file, "item_{j} = {j}")?;
        }
        file.flush()?;
    }
    git(&repo, &["add", "."])?;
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
            "-qm",
            "Interrupted import",
        ],
    )?;
    let mut data = vec![];
    let mut baseline = None;
    for width in if compare { vec![1, 2] } else { vec![2] } {
        let config = root.join(format!("plan-{width}.json"));
        write(&config, &plan(width)?)?;
        let run = root.join(format!("run-{width}"));
        let now = Instant::now();
        let status = start(&repo, &config, &run, 32, false, fixture_call)?;
        ensure!(status == "released", "Demo did not release");
        let receipt: Value = serde_json::from_slice(&fs::read(run.join("release/receipt.json"))?)?;
        let hash = digest(&run.join("release/source"))?;
        ensure!(
            baseline.get_or_insert(hash.clone()) == &hash,
            "Different outputs"
        );
        let mut waves = BTreeSet::new();
        let mut max_width = 0;
        let mut gaps = 0;
        let mut calls = 0;
        for e in fs::read_dir(&run)? {
            let e = e?;
            if e.file_name().to_string_lossy().starts_with("event-") {
                let event: Record = serde_json::from_slice(&fs::read(e.path())?)?;
                calls += 1;
                if event.reply.outcome == "gap" {
                    gaps += 1
                }
                if let Some(a) = event.assignment {
                    max_width = max_width.max(a.width);
                    waves.insert(a.wave);
                }
            }
        }
        ensure!(
            gaps == 1 && max_width == width,
            "Expected one enforced repair and width {width}"
        );
        data.push(
            json!({"parallel":width,"max_wave":max_width,"waves":waves.len(),"calls":calls,
            "elapsed_ms":now.elapsed().as_millis(),"synthetic_lines":lines,"hash":hash,"gaps":gaps,
            "metrics":receipt["metrics"],"release":run.join("release/source")}),
        );
    }
    write(&root.join("comparison.json"), &data)?;
    println!("{}", serde_json::to_string_pretty(&data)?);
    Ok(())
}
