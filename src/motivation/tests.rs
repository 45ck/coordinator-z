use super::*;
use crate::{Reply, prompt};
const ARMS: [Arm; 4] = [Arm::Plain, Arm::Tone, Arm::Structure, Arm::Both];

fn cursor(role: &str, hint: &str) -> Cursor {
    Cursor {
        role: role.into(),
        hint: hint.into(),
        index: 0,
        n: 1,
        id: 1,
    }
}
fn manifest(arm: Arm) -> Manifest {
    Manifest {
        arm,
        goal: "Recover interrupted imports".into(),
        base: "base".into(),
        initial: "candidate".into(),
        policy: "v".into(),
        contract: Some("plan".into()),
        trial_budget: 20,
    }
}
fn event(role: &str, hint: &str, verdict: &str) -> Record {
    let c = cursor(role, hint);
    Record {
        coaching: select(Arm::Both, &c, &[]),
        assignment: None,
        hint: hint.into(),
        role: role.into(),
        id: 1,
        index: 0,
        digest: "s".into(),
        previous: String::new(),
        reply: Reply {
            outcome: verdict.into(),
            report: "evidence".into(),
            goals: if verdict == "ready" {
                vec!["One".into()]
            } else {
                vec![]
            },
        },
    }
}

#[test]
fn interventions_cross_tone_and_structure_only_on_builders() -> Result<()> {
    let goals = ["Recover every shipment".into()];
    for role in ["review", "audit", "plan", "direct", "survey"] {
        let c = cursor(role, "none");
        let reference = prompt(&manifest(Arm::Plain), &c, &[], &goals)?;
        for arm in ARMS {
            assert!(select(arm, &c, &[]).is_none());
            assert_eq!(prompt(&manifest(arm), &c, &[], &goals)?, reference);
        }
    }
    for arm in ARMS {
        let c = cursor("build", "narrow");
        let msg = prompt(&manifest(arm), &c, &[], &goals)?;
        assert_eq!(msg.contains("Think bigger"), arm.tone());
        assert_eq!(msg.contains("every other team"), arm.structure());
        assert!(msg.contains("Recover every shipment") && msg.contains("No publication"));
        let quiet = select(arm, &cursor("build", "continue"), &[]).unwrap();
        assert!(quiet.bids.is_empty() && quiet.axis.is_none());
        assert!(!quiet.message().contains("Think bigger"));
    }
    Ok(())
}

#[test]
fn first_review_only_and_one_signal_at_a_time() {
    let c = cursor("build", "narrow");
    let start = select(Arm::Both, &c, &[]).unwrap();
    assert_eq!(start.chosen(), Some(Move::Expand));
    let mut history = vec![
        event("build", "narrow", "progress"),
        event("build", "continue", "built"),
        event("review", "none", "blocked"),
        event("review", "none", "narrow"),
        event("review", "none", "pass"),
    ];
    let next = select(Arm::Both, &c, &history).unwrap();
    assert_eq!(next.chosen(), Some(Move::Transfer));
    assert_eq!((next.bids[1].wins, next.bids[1].losses), (0, 1));
    assert_eq!(
        select(Arm::Both, &cursor("build", "gap"), &history)
            .unwrap()
            .chosen(),
        Some(Move::Trace)
    );
    history[3].reply.outcome = "pass".into();
    let success = select(Arm::Both, &c, &history).unwrap();
    assert_eq!((success.bids[0].wins, success.bids[0].losses), (1, 0));
    assert_eq!(success.chosen(), Some(Move::Expand));
}

#[test]
fn score_and_pipeline_properties() {
    for w in 0..64 {
        for l in 0..64 {
            let u = |w, l| Bid::new(Move::Own, 100, w, l).utility;
            assert!(u(w + 1, l) >= u(w, l) && u(w, l + 1) <= u(w, l));
        }
    }
    assert_eq!(rate(0, 0), None);
    for n in 0..=6 {
        for d in 0..=7 {
            for a in 0..=7 {
                for v in 0..=7 {
                    for i in 0..=7 {
                        let result = counts(n, d, a, v, i);
                        assert_eq!(
                            result.is_ok(),
                            [n, d, a, v, i].windows(2).all(|p| p[0] >= p[1])
                        );
                        if let Ok(f) = result
                            && n > 0
                        {
                            assert_eq!(f.yield_bps, Some((i * 10_000 / n) as i64));
                            if f.yield_bps == Some(10000) {
                                assert_eq!([d, a, v], [n, n, n]);
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(counts(10, 10, 9, 5, 3).unwrap().yield_bps < counts(10, 6, 6, 5, 5).unwrap().yield_bps);
}

#[test]
fn evidence_resets_on_repair_and_discovery() -> Result<()> {
    let mut h = vec![
        event("survey", "define", "ready"),
        event("build", "own", "built"),
        event("review", "none", "pass"),
    ];
    let pre = flow(&h, 1, false)?;
    assert_eq!((pre.verified, pre.integrated), (1, 0));
    h.push(event("audit", "none", "gap"));
    h.last_mut().unwrap().reply.goals.push("Retry".into());
    assert_eq!(flow(&h, 2, false)?.unverified, 2);
    assert!(flow(&h, 2, true).is_err());
    let mut build = event("build", "gap", "built");
    build.index = 1;
    h.push(build);
    h.push(event("review", "none", "pass"));
    let mut retry = event("review", "none", "pass");
    retry.index = 1;
    h.push(retry);
    h.push(event("audit", "none", "pass"));
    assert_eq!(flow(&h, 2, true)?.conditional_bps, [Some(10000); 4]);
    assert_eq!(flow(&h, 1, true)?.integrated, 1);
    Ok(())
}

#[test]
fn factorial_effect_requires_matching_runs() -> Result<()> {
    let h = vec![
        event("survey", "define", "ready"),
        event("build", "own", "built"),
        event("review", "none", "pass"),
        event("audit", "none", "pass"),
    ];
    let mut group = Vec::new();
    for arm in ARMS {
        let success = arm == Arm::Both;
        group.push(Trial {
            manifest: manifest(arm),
            delivery: flow(if success { &h } else { &h[..2] }, 1, success)?,
            sessions: if success { 4 } else { 2 },
            status: if success { "released" } else { "paused" }.into(),
        });
    }
    assert_eq!(evaluate(&group)?["integrated_interaction_bps"], 10000);
    assert_eq!(contrast([30, 31, 48, 54]), 5);
    group.swap(1, 2);
    assert!(evaluate(&group).is_err());
    group.swap(1, 2);
    group[1].manifest.initial = "changed".into();
    assert!(evaluate(&group).is_err());
    group[1].manifest.initial = "candidate".into();
    group[2].manifest.trial_budget += 1;
    assert!(evaluate(&group).is_err());
    Ok(())
}

#[test]
fn exhausted_guidance_has_a_neutral_fallback() {
    let d = Decision {
        arm: Arm::Structure,
        axis: Some(Axis::Depth),
        bids: vec![
            Bid::new(Move::Falsify, 100, 0, 1000),
            Bid::new(Move::Transfer, 80, 0, 1000),
        ],
    };
    assert_eq!(d.chosen(), None);
    assert_eq!(d.message(), "Complete the assigned outcome.");
}
