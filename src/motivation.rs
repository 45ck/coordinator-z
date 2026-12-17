//! Evidence-driven builder messages. These choices cannot change a role,
//! write scope, acceptance test, call budget, or gate transition.
use super::{Cursor, Manifest, Record};
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    path::Path,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Arm {
    Plain,
    Tone,
    Structure,
    #[default]
    Both,
}

impl Arm {
    pub fn configured() -> Result<Self> {
        match env::var("COORD_PROMPT_ARM").as_deref() {
            Err(env::VarError::NotPresent) | Ok("both") => Ok(Self::Both),
            Ok("plain") => Ok(Self::Plain),
            Ok("tone") => Ok(Self::Tone),
            Ok("structure") => Ok(Self::Structure),
            _ => bail!("COORD_PROMPT_ARM must be plain, tone, structure or both"),
        }
    }
    fn tone(self) -> bool {
        matches!(self, Self::Tone | Self::Both)
    }
    fn structure(self) -> bool {
        matches!(self, Self::Structure | Self::Both)
    }
}

// An axis indicates an observed need, never a claim about the model's mind.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Axis {
    Ambition,
    Breadth,
    Depth,
    Persistence,
    Integration,
    Quality,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Move {
    Own,
    Expand,
    Transfer,
    Falsify,
    Deliver,
    Demonstrate,
    Trace,
    Recover,
    Simplify,
    Reproduce,
    Reroute,
    Follow,
}

impl Move {
    fn words(self) -> &'static str {
        match self {
            Self::Own => {
                "Take the whole outcome as your Z. What can the user do when this is finished? Choose your own X from today's Y and implement it through the last handoff."
            }
            Self::Expand => {
                "Imagine every other team succeeded. What still fails for the user here? Treat examples as a category. Follow its actors, dependencies and failure paths until no material in-scope gap remains."
            }
            Self::Transfer => {
                "What comparable problem has another field solved? Use available research and repository evidence to test a different mechanism here. Reject analogies that fail a control case."
            }
            Self::Falsify => {
                "What would make your explanation wrong? Find the smallest counterexample, test a control and fix the mechanism. Report contradictory evidence."
            }
            Self::Deliver => {
                "Implement the working path now. Keep going after the first passing example until the user can complete the entire assigned workflow."
            }
            Self::Demonstrate => {
                "What can the user actually do now? Replace extra reporting with the missing behavior and show the decisive check."
            }
            Self::Trace => {
                "Follow one real case across the handoff. Find the first broken contract, fix it within your scope and check the integrated result."
            }
            Self::Recover => {
                "Interrupt the real workflow at its weakest boundary. Check recovery, retries and the final result for loss or duplication."
            }
            Self::Simplify => {
                "Which pieces does Z actually need? Simplify your changes while preserving all required behavior. Verify the original case."
            }
            Self::Reproduce => {
                "Reproduce the specific failure, fix its cause and test the surrounding workflow for regressions."
            }
            Self::Reroute => {
                "The previous route stalled. Isolate the obstacle and try a materially different authorized approach. Surface a genuine blocker."
            }
            Self::Follow => {
                "Apply the director's alternative where it fits Z. Check the original failing case and the next adjacent case."
            }
        }
    }

    fn penalty(self) -> i64 {
        // Communication charge per started 80 bytes plus scope-drift risk.
        let risk = match self {
            Self::Transfer => 6,
            Self::Expand => 4,
            Self::Recover => 3,
            _ => 1,
        };
        self.words().len().div_ceil(80) as i64 + risk
    }
}

fn diagnose(cue: &str) -> (Axis, [Move; 2]) {
    use Move::*;
    match cue {
        "own" => (Axis::Ambition, [Own, Expand]),
        "narrow" => (Axis::Breadth, [Expand, Transfer]),
        "planning" => (Axis::Persistence, [Deliver, Demonstrate]),
        "paperwork" => (Axis::Persistence, [Demonstrate, Deliver]),
        "assumption" => (Axis::Depth, [Falsify, Transfer]),
        "overbuilt" => (Axis::Quality, [Simplify, Demonstrate]),
        "gap" => (Axis::Integration, [Trace, Recover]),
        "stalled" => (Axis::Persistence, [Reroute, Falsify]),
        "redirect" => (Axis::Depth, [Follow, Falsify]),
        "blocked-build" => (Axis::Persistence, [Reroute, Reproduce]),
        _ => (Axis::Quality, [Reproduce, Falsify]),
    }
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bid {
    strategy: Move,
    wins: u64,
    losses: u64,
    penalty: i64,
    utility: i64,
}
impl Bid {
    fn new(strategy: Move, fit: u64, wins: u64, losses: u64) -> Self {
        // Laplace smoothing. Scores are policy points, not causal estimates.
        let penalty = strategy.penalty();
        let benefit = (u128::from(fit) * (u128::from(wins) + 1))
            / (u128::from(wins) + u128::from(losses) + 2);
        Self {
            strategy,
            wins,
            losses,
            penalty,
            utility: benefit as i64 - penalty,
        }
    }
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Decision {
    arm: Arm,
    axis: Option<Axis>,
    // Highest utility first, primary on ties. Empty during quiet progress
    // and in the two arms without structural interventions.
    bids: Vec<Bid>,
}

impl Decision {
    fn chosen(&self) -> Option<Move> {
        self.bids
            .first()
            .filter(|b| b.utility > 0)
            .map(|b| b.strategy)
    }
    pub fn message(&self) -> String {
        if self.axis.is_none() {
            return "Continue from the changed candidate. Keep the same Z.".into();
        }
        let mut lines = vec!["Complete the assigned outcome."];
        if self.arm.tone() {
            lines.push("Think bigger. You own this outcome. Proceed fully. Be candid about anything that still fails.");
        }
        if let Some(action) = self.chosen() {
            lines.push(action.words())
        }
        lines.join(" ")
    }
}

// One first substantive review per goal assignment. Re-review of an
// unchanged assignment never awards a second win. Evidence is local to a run.
fn outcomes(records: &[Record], cue: &str, choices: [Move; 2]) -> [(u64, u64); 2] {
    let mut pending = BTreeMap::new();
    let mut stats = [(0, 0); 2];
    for r in records {
        if r.role == "build" {
            if r.hint != "continue" {
                pending.remove(&r.index);
                if r.hint == cue
                    && let Some(m) = r.coaching.as_ref().and_then(Decision::chosen)
                    && let Some(i) = choices.iter().position(|&x| x == m)
                {
                    pending.insert(r.index, i);
                }
            }
            if matches!(r.reply.outcome.as_str(), "blocked" | "needs_user") {
                pending.remove(&r.index);
            }
        } else if r.role == "review"
            && !matches!(r.reply.outcome.as_str(), "blocked" | "needs_user")
            && let Some(i) = pending.remove(&r.index)
        {
            if r.reply.outcome == "pass" {
                stats[i].0 += 1
            } else {
                stats[i].1 += 1
            }
        }
    }
    stats
}

pub(super) fn select(arm: Arm, c: &Cursor, records: &[Record]) -> Option<Decision> {
    if c.role != "build" {
        return None;
    }
    if c.hint == "continue" {
        return Some(Decision {
            arm,
            axis: None,
            bids: vec![],
        });
    }
    let (axis, choices) = diagnose(&c.hint);
    let mut bids = vec![];
    if arm.structure() {
        let stats = outcomes(records, &c.hint, choices);
        for (i, strategy) in choices.into_iter().enumerate() {
            let (wins, losses) = stats[i];
            bids.push(Bid::new(strategy, [100, 80][i], wins, losses));
        }
        if bids[1].utility > bids[0].utility {
            bids.swap(0, 1)
        }
    }
    Some(Decision {
        arm,
        axis: Some(axis),
        bids,
    })
}

// Every member of the cohort has one stable slot. The fixed-plan view
// excludes newly discovered gaps from the denominator, but they still
// block the final audit. Live status uses the entire known set.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub(super) struct Flow {
    pub opportunities: usize,
    discovered: usize,
    attempted: usize,
    verified: usize,
    integrated: usize,
    unverified: usize,
    // Conditional rates in basis points. An empty denominator is undefined.
    conditional_bps: [Option<i64>; 4],
    yield_bps: Option<i64>,
}

fn rate(n: usize, d: usize) -> Option<i64> {
    (d != 0).then(|| ((n as u128 * 10_000) / d as u128) as i64)
}

pub(super) fn flow(records: &[Record], n: usize, accepted: bool) -> Result<Flow> {
    let mut discovered = 0;
    let mut attempted = BTreeSet::new();
    let mut verified = BTreeSet::new();
    for r in records {
        if r.role == "build"
            || r.reply.outcome == "gap"
            || r.reply.outcome == "blocked"
            || (r.role == "review" && r.reply.outcome != "pass")
        {
            verified.clear();
        }
        discovered += r.reply.goals.len();
        if r.index >= n {
            continue;
        }
        if r.role == "build" {
            attempted.insert(r.index);
        }
        if r.role == "review" && r.reply.outcome == "pass" {
            ensure!(attempted.contains(&r.index), "Approval without a build");
            verified.insert(r.index);
        }
    }
    let d = discovered.min(n);
    let a = attempted.len();
    let v = verified.len();
    if accepted {
        ensure!(
            n > 0
                && records
                    .last()
                    .is_some_and(|e| e.role == "audit" && e.reply.outcome == "pass"),
            "Missing independent audit"
        );
    }
    counts(n, d, a, v, if accepted { n } else { 0 })
}

fn counts(n: usize, d: usize, a: usize, v: usize, i: usize) -> Result<Flow> {
    ensure!(
        i <= v && v <= a && a <= d && d <= n,
        "Invalid delivery funnel or incomplete release"
    );
    Ok(Flow {
        opportunities: n,
        discovered: d,
        attempted: a,
        verified: v,
        integrated: i,
        unverified: n - v,
        conditional_bps: [rate(d, n), rate(a, d), rate(v, a), rate(i, v)],
        yield_bps: rate(i, n),
    })
}

#[derive(Debug, Serialize)]
pub(super) struct Trial {
    pub manifest: Manifest,
    pub status: String,
    pub sessions: usize,
    pub delivery: Flow,
}

fn contrast([a, b, c, d]: [i64; 4]) -> i64 {
    (d - c) - (b - a)
}

fn evaluate(group: &[Trial]) -> Result<Value> {
    let expected = [Arm::Plain, Arm::Tone, Arm::Structure, Arm::Both];
    ensure!(group.len() == 4, "Four arms required");
    let base = &group[0].manifest;
    ensure!(
        base.contract.is_some() && base.trial_budget > 0,
        "Use recorded swarm runs"
    );
    let mut delivered = [0; 4];
    let mut reviewed = [0; 4];
    for (j, t) in group.iter().enumerate() {
        let m = &t.manifest;
        ensure!(
            m.arm == expected[j],
            "Expected {:?} at position {}",
            expected[j],
            j + 1
        );
        ensure!(
            m.contract == base.contract
                && m.goal == base.goal
                && m.base == base.base
                && m.initial == base.initial
                && m.policy == base.policy
                && m.trial_budget == base.trial_budget
                && t.delivery.opportunities == group[0].delivery.opportunities,
            "Different experiment conditions"
        );
        ensure!(
            t.sessions <= m.trial_budget
                && matches!(t.status.as_str(), "paused" | "blocked" | "released"),
            "Trial incomplete or outside budget"
        );
        delivered[j] = t
            .delivery
            .yield_bps
            .ok_or_else(|| anyhow::anyhow!("Empty cohort"))?;
        reviewed[j] = rate(t.delivery.verified, t.delivery.opportunities).unwrap();
    }
    Ok(
        json!({"runs":group,"integrated_interaction_bps":contrast(delivered),
        "verified_interaction_bps":contrast(reviewed)}),
    )
}

// Replay the same gates used by status. No model, command from the plan,
// or executable from the candidate is invoked during comparison.
pub(super) fn compare(paths: &[String]) -> Result<()> {
    ensure!(
        paths.len() == 4,
        "Use coord compare <plain> <tone> <structure> <both>"
    );
    let mut group = vec![];
    for path in paths {
        let trial = super::execute(
            Path::new(path),
            0,
            |_, _, _| bail!("Unexpected dispatch"),
            None,
            true,
        )?;
        group.push(trial);
    }
    println!("{}", serde_json::to_string_pretty(&evaluate(&group)?)?);
    Ok(())
}

#[cfg(test)]
mod tests;
