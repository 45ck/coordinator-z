Coordinator Z
=============

A Rust controller for Codex CLI with an executable Lean 4 policy.
Give it a user outcome **Z**. A survey identifies what works today **Y**.
Specialists choose and revise the work **X**. The controller keeps the
original objective in view across fresh sessions. The default mode is serial.
Swarm mode dispatches independent builders in parallel and gates a local
source release with Lean, executable tests and optional measurement targets.

New in 0.4
----------

The `Rust coaching policy <src/motivation.rs>`_ chooses builder guidance
using earlier review outcomes. It records each decision and recomputes it
on replay. Run ``coord demo`` to see the messages. Use ``coord status`` to
inspect the delivery funnel and ``coord compare`` to compare four matched
swarm runs. See the `mathematical model and experiment <docs/Motivation.rst>`_
and the `coordinator agent definition <coordinator.toml>`_.

New in 0.3
----------

Read the `swarm guide <docs/Swarm.rst>`_ or run the offline example with
Git, Python 3 and Lean 4.19.0 installed::

    cargo run --locked --release -- swarm-demo ../orders-run

The example launches two independent producers, catches a broken handoff
that the scripted reviewers miss and ships the repaired CLI locally.
For live work, discover drafts a plan from your outcome and a Git snapshot.
Inspect every command before running swarm. It executes host commands
outside the Codex sandbox. Use a trusted plan and an isolated machine.

See the `example contract <examples/orders.json>`_, the
`research and design choices <examples/research.json>`_ and the field guides
on `adaptive management <docs/guides/01-Adaptive-management.pdf>`_ and
`completion evidence <docs/guides/02-Completion-and-evidence.pdf>`_.

Try it offline
--------------

Install Git, Rust 1.89 or newer and Lean 4.19.0. Put lean on PATH or set
COORD_LEAN to its absolute executable path. From the project root run::

    cargo run --locked --release -- demo

Watch a simulated order importer duplicate a record on restart. The first
failure goes straight to the builder. When that fix fails again, the director
steps in. The demo runs the actual Lean gate with scripted replies. It needs
no API key or Codex account.

Serial mode on your repository
------------------------------

Install and sign into Codex CLI. Set COORD_CODEX if necessary. Run only with
trusted repositories in an isolated environment without privileged hooks,
ambient write connectors or sensitive credentials. Live sessions incur usage.
Start from the coordinator project directory::

    cargo run --locked --release -- check
    cargo run --locked --release -- run ../example "Import each order exactly once, even after a restart" ../run-01
    cargo run --locked --release -- status ../run-01
    cargo run --locked --release -- resume ../run-01

Use a clean Git root and a new run directory outside it. Only tracked,
regular files are copied. No submodules, symlinks, ignored dependencies or
Git metadata. Inspect the proposed files under run-01/candidate. No merge,
push or deployment is performed. Protect run logs and only resume your own
unchanged runs with the same build. See Usage.toml for limits and exit codes.

Management rule
---------------

A survey that supplies outcomes skips the planning session. The controller
asks for a short verdict and the decisive observation. It routes actionable
feedback with the next assignment. It never polls an active model for status.

For a recurring issue within one run let r count unresolved attempts for that
goal and issue, b indicate a reported blocker and c indicate that a previous
inline correction of this kind passed review. The decision rule in Gate.lean
uses the following heuristic::

    gain = 1 + b + r
    cost = 1 + min(1, c)
    consult a director only when gain > cost

A hard authority boundary stops work immediately. Repeating a previously
escalated failure on the same candidate stops the loop. A changed candidate
with more work to do gets a continuation. Change alone never earns approval.
The score expresses a policy preference, not an empirical probability.

Each technical revision requires fresh reviews of every goal and a separate
end-to-end audit. A new integration gap becomes another obligation. Run
history supplies feedback locally and never trains a shared model.

Verification
------------

Run the Rust suite and the bounded models from the repository root::

    cargo test --locked
    lean Gate.lean
    lean Delivery.lean
    java -cp /path/to/tla2tools.jar tlc2.TLC -config Delivery.cfg Delivery.tla
    java -cp /path/to/tla2tools.jar tlc2.TLC -config Runtime.cfg Runtime.tla
    java -cp /path/to/tla2tools.jar tlc2.TLC -config AdaptiveManagement.cfg AdaptiveManagement.tla

Gate.lean runs for every transition. Runtime.tla models the session protocol.
AdaptiveManagement.tla isolates one class of feedback. The formal directory
contains a wider, abstract model of a concurrent organisation. Delivery.tla checks allocation,
freshness and conditional progress for a small swarm. The controller
serializes integration decisions and reviews in both modes. The standalone TOML role alone cannot
enforce the protocol.

Trust the host, sandbox and evidence sources only to the extent independently
justified. Distinct sessions can use the same model. These checks do not
prove that a model report is true, that every requirement was discovered, or
that the Rust implementation refines the TLA+ models.

Released under the MIT license.
