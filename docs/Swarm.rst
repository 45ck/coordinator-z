Swarm delivery
==============

Start with the user outcome Z. The repository snapshot and its measured
behaviour are Y. The open work X can grow as specialists find missing
requirements. Work stops at a verified local release, a blocked decision, a
controller error or a resumable budget pause. Only the first is success.

Try the failure first
---------------------

Install Git, Python 3 (python on Windows, python3 elsewhere) and Lean 4.19.0.
Use the Windows release executable or build with Rust 1.89+ using
``cargo build --locked --release``. Run these commands with coord on PATH
or use the path to the binary. Pick a new output directory each time::

    coord swarm-demo ../orders-run
    coord status ../orders-run/run-2
    python ../orders-run/run-2/release/source/app.py

The demo creates a tiny Git repository. Two isolated workers implement an
order feed and a recovery function. A third depends on both. Its first CLI
prints the unrecovered input. The scripted reviewers pass the individual
parts. The smoke command catches the duplicate, the controller adds a repair
and all four obligations get fresh reviews. The released CLI prints 41 42.
The workers are scripted. Lean, filesystem merging, Git, the test commands
and the release checks run for real.

Use a repository
----------------

Start from a clean trusted Git root. Use a disposable isolated host without
secrets, ambient connectors or elevated privileges. Sign in to Codex CLI.
Only regular tracked files enter the snapshot. Provide dependencies in the
environment or via the trusted checks. Allow disk for a full copy per worker,
an inventory per wave and temporary test copies. No submodules or symlinks.

1. Request one read-only discovery session or write a plan like
   ``examples/orders.json``. The final optional argument supplies research as
   an array of source, finding and transfer records. See
   ``examples/research.json`` for the design studies behind this controller.
   Use evidence appropriate to your own project. The agents work offline
   with respect to web search. They do not fetch or validate those links::

       coord discover ../project "Recover every order exactly once after a restart" ../study

2. Inspect the proposed ``../study/draft.json``. Review the outcomes, paths,
   prerequisite IDs, worker profiles and every command. Edit it as needed.
   **The plan is executable input.** A swarm launches its checks as host
   processes in disposable source copies, outside the Codex sandbox.
   Checks can execute modified repository code. Never run an untrusted
   draft. A zero exit means pass. Supply independent, meaningful oracles
   outside the write envelope. Each command receives a fresh copy and has
   a ten-minute timeout. Combine build and execution in one trusted driver
   if the test needs a build. Use an absolute executable path where possible.

3. Run the approved plan. Live sessions incur usage. The last argument is
   the maximum number of Codex calls for this invocation, including any
   speculative results discarded after a worker cannot finish::

       coord swarm ../project ../study/draft.json ../delivery 32
       coord status ../delivery
       coord swarm-resume ../project ../study/draft.json ../delivery 32

   Resume a paused run with the same build, original checkout and unchanged
   plan. A plan hash mismatch fails. Status never executes checks or models.
   Exit 2 indicates a block, 3 a pause, and 1 a controller error. Inspect
   error logs. If the candidate changed outside a recorded event, preserve
   the run for diagnosis and start a new one.

4. Consume ``release/source`` and ``release/receipt.json`` only when status shows
   ``released``. A receipt identifies the source base, policy, plan, audit,
   file digest, measurements, check logs and event history. The receipt and
   local files require a trusted host. Hashes do not authenticate a writer.
   Publishing to a remote, updating a source branch and deploying to users
   remain separate decisions. A source snapshot is the release unit here.
   To test an installable product, have smoke build, install and run it
   in an isolated location. A successful run does not monitor later drift.

What gets enforced
------------------

The plan fixes the original outcomes. The survey can add missing work.
The first build pass takes topological layers in a stable order. Each wave
is a consecutive prefix with distinct qualified profiles, completed
prerequisites and disjoint file or directory scopes. Use relative paths
with forward slashes. A parent conflicts with its children. The cap is
1 to 32, further bounded by the remaining calls. A blocked prefix can leave
capacity idle. Dependency completion here means the producer was integrated.
The final evidence still has to cover all goals.

``Delivery.lean`` ranks eligible profiles by the following policy::

    score = floor(100 * (wins + 1) / (wins + losses + 2)) - 10 * cost

Cost is a positive relative session cost. A first independent review counts
once per assignment. Human input and blocked reviews do not score. All first
wave profiles start with equal priors. Feedback is per skill within this
run. The choice is greedy and ties use plan order. Profiles are specialized
instructions to separate sessions. They can share a model and account.
There is no inference about real people or cross-run training.

The wave's world.json records file hashes and sizes, dependency edges,
outcomes, skills and scores. Context includes the 24 largest components
and up to 24 frequent top-level path pairs in the last 64 commits, ignoring
bulk commits over 64 files. Co-change is a clue to inspect an interface.
It does not grant authority or imply a dependency. The complete inventory
can still miss environmental behaviour, external services and user intent.

Each worker gets a separate snapshot. The controller checks the entire
wave for scope violations before copying any result. It checks affected
files against the wave base, integrates in goal order and verifies the
resulting inventory. Changes from an unfinished speculative suffix are
discarded. A human input request stops the wave. Subsequent repairs run one
at a time. A survey or audit gap goes to an integration specialist within
the union of the approved scopes. Every revision needs fresh approvals.

The existing Gate.lean feedback policy decides whether to continue, hint,
ask a director or stop. The executable checks override a false model pass.
A missed integration check becomes an obligation. Repeated failure of that
same check routes to blocked feedback. A new gap gets a review and the
shared integration and smoke checks. The controller cannot invent a new
trusted host command. If a gap needs a new oracle, revise the plan and
start a new run.

Measurable improvement
----------------------

A plan may include a ``targets`` array. Each entry needs a unique name,
positive integer factor, direction and an argv array. For example::

    {"name":"verified cases per fixed interval","higher":true,
     "factor":1000,"measure":["/opt/judges/verified-throughput"]}

The command must print one positive unsigned integer and exit zero on both
the frozen baseline and candidate. Keep diagnostics out of the combined
output log. Use a trusted harness with the same workload, units, hardware,
quality floors and trial protocol. For noisy performance metrics, aggregate
repeated runs inside that harness. The delivery gate checks exact ratios::

    higher     baseline * factor <= observed
    lower      observed * factor <= baseline

Zero and missing measurements cannot establish a ratio. Without targets,
the release makes no numerical improvement claim. For a zero baseline use
an absolute acceptance test. Each target supplements all correctness checks.
The controller repeats measurements during audit and release. An invalid
measurement stops the run. A missed threshold at audit requires a repair.

Verification and limits
-----------------------

Run ``coord bench ../comparison 2000000`` to compare width one and two on
the same synthetic repository. The extra lines are Python assignments in
10,000-line files. The benchmark checks equal final digests, a detected
gap and the intended wave width. It records elapsed time, calls and waves
in comparison.json. Fixed order, caches and machine load affect timings.
It measures controller and filesystem work. Test real engineering outcomes
on held-out tasks before making claims about agent productivity.

``Delivery.tla`` checks two producers, a dependent integrator and two
available workers. Delivery.cfg and Serial.cfg allow up to two repairs
and explicit blocks. Reliable.cfg removes failure and repair events.
Under weak fairness of progress steps, the finite models check eventual
termination and, in the reliable case, eventual release. Unbounded work,
unavailable services and repeatedly discovered requirements can prevent
a real release. The policy proves conditions on supplied evidence. Its
assumptions include accurate execution reports, adequate tests, a trusted
dispatcher, correct sandboxing and stable files. The model is an abstraction
and does not prove that every Rust execution refines it.
