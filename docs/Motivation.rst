Builder motivation and evidence
===============================

The coordinator chooses the next message. Builders own the technical route.
Reviewers and auditors make separate decisions. The Rust controller runs the
same authority, scope, call budget and Lean gates for every prompt variant.
The standalone coordinator.toml describes the role. Run the controller for
enforcement. It embeds the definition at build time.

Run ``coord demo`` for the short offline trace. In a live or scripted run,
``coord status <run>`` reports the prompt arm, outstanding evidence and the
delivery funnel. The event file of each builder records its coaching decision.
No additional agent session is needed to choose a message.

Choosing a message
------------------

An observed cue selects the need and two candidate responses. The signals
refer to a specific task. They are not psychological estimates of a person.

======================  =============  ============================================
Observation             Need           Primary and alternative
======================  =============  ============================================
New assignment          Ambition       Own the whole outcome or expand the example
Partial solution        Breadth        Expand the category or transfer prior art
Unsupported assumption  Depth          Falsify the premise or test an analogy
Planning only           Persistence    Implement now or demonstrate real behavior
Paperwork               Persistence    Demonstrate real behavior or implement now
Unchanged progress      Persistence    Change the approach or test the premise
Blocked builder         Persistence    Change the approach or reproduce the defect
Audit gap               Integration    Trace the handoff or exercise recovery
Overbuilt solution      Quality        Simplify or demonstrate necessary behavior
Revision                Quality        Reproduce the defect or test the premise
Director redirect       Depth          Follow the alternative or test the premise
Changed progress        Quiet          Continue without another intervention
======================  =============  ============================================

For each strategy and cue in this run, let w and l count successes and
failures on the first substantive review following its assignment.
A continuation carries the original assignment forward. Blocked and
authority outcomes earn no credit. A later re-review cannot earn a second
win. The current selector uses integer policy points::

    fit       = 100 for the primary response, 80 for the alternative
    benefit   = floor(fit * (wins + 1) / (wins + losses + 2))
    cost      = ceil(UTF-8 bytes of the strategy / 80)
    risk      = 6 for transfer, 4 for expansion, 3 for recovery, 1 otherwise
    utility   = benefit - cost - risk
    selection = highest positive utility, preferring the primary on a tie

When neither bid is positive the controller omits structural coaching.
These constants are design choices. A first review is a noisy proxy for
message usefulness. The score is not a measured causal effect. The survey
still searches for material requirements beyond the first example. An
audit can add missing work. Exact duplicate outcome text after whitespace
normalization is rejected. Different descriptions can still overlap.

The policy hash binds the Rust sources and agent definition. The manifest
fixes the prompt arm at creation. Every replay recomputes the bids and
selection from earlier events. A mismatch stops replay. A trusted host is
required. An attacker able to rewrite the entire run can also rewrite hashes.
Keep the matching binary for previous versions of a run.

Delivery math
-------------

Let N be the cohort size. D counts discovered goals, A distinct goals assigned
a build attempt, V distinct current passing reviews and I goals accepted as
an integrated whole. One slot gets at most one credit in each stage::

    0 <= I <= V <= A <= D <= N
    I/N = (D/N) * (A/D) * (V/A) * (I/V)

The identity applies when the denominators exist. Status reports these
conditional rates in that order as whole basis points, rounded down.
An undefined rate is null. Yield uses I/N directly to avoid compounding
rounding. A build, review failure, blocked feedback or new gap invalidates
review credit. Complete delivery requires every slot and a passing final
audit. In swarm mode a local release is also required. A paused or blocked
run has zero integrated credit. A changed file, a longer report and more
lines of code never count as a passing review.

Status uses all known goals, including discoveries. The comparison uses
only the original plan slots as its fixed denominator. New goals must still
pass before any integrated credit is awarded. Undiscovered real-world
requirements remain unknown. Neither rate establishes full semantic coverage.

Comparing prompts
-----------------

Set COORD_PROMPT_ARM for a new run. The four choices vary only the builder
wording. Plain uses the common assignment, tone adds encouragement,
structure selects a strategy, and both combines them. Both is the default.
The remaining roles receive the same instructions. Resuming uses the
recorded arm regardless of the current environment.

The following PowerShell example uses an already reviewed plan and four
new output directories. **These are four paid runs.** Use an isolated
host and inspect executable checks as described in the swarm guide.
The environment change below is scoped to the experiment::

    $saved = $env:COORD_PROMPT_ARM
    try {
        foreach ($arm in 'plain','tone','structure','both') {
            $env:COORD_PROMPT_ARM = $arm
            coord swarm ../project ../approved.json "../run-$arm" 32
            if ($LASTEXITCODE -notin 0,2,3) { throw "Trial failed" }
        }
    } finally {
        $env:COORD_PROMPT_ARM = $saved
    }
    coord compare ../run-plain ../run-tone ../run-structure ../run-both

Comparison replays the runs with Lean. It launches no models or project
checks. It rejects resumed trials, incorrect arm order, mismatched plans,
objectives, Git bases, initial file digests, policy builds or call budgets.
A failed controller invocation should be investigated and rerun. The
comparison cannot verify external model identity, service settings or the
quality of a supplied test. Control these separately.

For each reported outcome y the interaction is measured in basis points::

    (y_both - y_structure) - (y_tone - y_plain)

A positive interaction means encouragement gained more under structural
guidance in that quartet. Compare absolute outcomes too. One quartet
cannot establish causality. Repeat on held-out tasks, randomize execution
order, keep the model and resources fixed, and record costs and violations.
Scripted runs test the machinery. They cannot establish model improvement.
