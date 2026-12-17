import Init

/- Lean 4.19.0. Check with "lean CoordinatorZ.lean". No external imports.
   For each stable mandate, instantiate R (repository state), G (obligations,
   including interfaces), A (specialists), and V (evidence context keys).
   Supply independent evidence for meets and integrated. Prove adequate.
   A change of intent starts a new mandate. A new revision reopens stale work.
   Y and X describe the repository. Z is a property of the management trace.
   next and portfolio are advisory functions. Safe gates every actual action.
   reachZ is conditional on honest observations and decreasing response ranks.
   The TLA+ model is a separate finite operational model, not a refinement proof. -/

namespace CoordinatorZ

/- A revision identifies the entire evidence context, including requirements,
   source, inputs, environment, checks and integrated artifact. -/
structure Mandate (Repo Goal Agent Rev : Type) where
  revision : Repo → Rev
  intent : Repo → Prop
  required : Goal → Prop
  depends : Goal → Goal → Prop
  meets : Repo → Goal → Prop
  integrated : Repo → Prop
  authorized : Agent → Goal → Prop
  mayReview : Agent → Goal → Prop
  mayAudit : Agent → Prop
  adequate : ∀ y, (∀ g, required g → meets y g) → integrated y → intent y

variable {R G A V : Type}

structure Receipt (Agent Rev : Type) where
  revision : Rev
  producer : Agent
  reviewer : Agent

structure Y (R G A V : Type) where
  repo : R
  known : G → Prop
  accepted : G → Prop
  evidence : G → Receipt A V
  auditRev : V
  auditor : A
  declared : Bool

variable (m : Mandate R G A V)

def Valid (s : Y R G A V) (g : G) : Prop :=
  let e := s.evidence g
  s.known g ∧ e.revision = m.revision s.repo ∧
  e.producer ≠ e.reviewer ∧ m.authorized e.producer g ∧ m.mayReview e.reviewer g ∧
  m.meets s.repo g ∧ ∀ d, m.depends g d → s.accepted d

def X (s : Y R G A V) (g : G) : Prop :=
  s.known g ∧ ¬ (s.accepted g ∧ Valid m s g)

def Hidden (s : Y R G A V) (g : G) : Prop :=
  m.required g ∧ ¬ s.known g

/- Coverage and adequacy are obligations on the repository adapter.
   An empty backlog alone cannot supply either proof. -/
structure Release (s : Y R G A V) : Prop where
  coverage : ∀ g, m.required g → s.known g
  closed : ∀ g, s.known g → s.accepted g ∧ Valid m s g
  fresh : s.auditRev = m.revision s.repo
  independent : ∀ g, s.accepted g → s.auditor ≠ (s.evidence g).producer
  permitted : m.mayAudit s.auditor
  integrated : m.integrated s.repo

theorem Release.no_gaps {s : Y R G A V} (h : Release m s) (g : G) :
    ¬ X m s g := fun x => x.2 (h.closed g x.1)

theorem release_sound {s : Y R G A V} (h : Release m s) : m.intent s.repo := by
  apply m.adequate s.repo _ h.integrated
  intro g hg
  obtain ⟨_, _, _, _, _, ok, _⟩ := (h.closed g (h.coverage g hg)).2
  exact ok

theorem stale_reopens {s : Y R G A V} {g} (k : s.known g)
    (old : (s.evidence g).revision ≠ m.revision s.repo) : X m s g :=
  ⟨k, fun h => old h.2.2.1⟩

theorem self_review_reopens {s : Y R G A V} {g} (k : s.known g)
    (same : (s.evidence g).producer = (s.evidence g).reviewer) : X m s g :=
  ⟨k, fun h => h.2.2.2.1 same⟩

theorem discovery_blocks_release {s : Y R G A V} {g} (gap : Hidden m s g) :
    ¬ Release m s := fun h => gap.2 (h.coverage g gap.1)

inductive Direction where
  | elicitZ | assign | requestReview | requestAudit | accept | reassign
  | escalate | track | reopen | report
  deriving DecidableEq, Repr

inductive Technical where
  | edit | execute | verify | prove | integrate | publish
  deriving DecidableEq, Repr

inductive Actor (A : Type) where
  | coordinator | specialist (who : A) | environment

inductive Action where
  | manage (d : Direction)
  | perform (op : Technical)
  | contextChange

def Allowed : Actor A → Action → Prop
  | .coordinator, .manage _ => True
  | .specialist _, .perform _ => True
  | .environment, .contextChange => True
  | _, _ => False

theorem no_technical_action (op : Technical) :
    ¬ Allowed (Actor.coordinator (A := A)) (.perform op) := fun h => h

/- Operational rule for one known obligation. The adapter derives these signals
   from evidence, permissions, dependencies, leases and available resources. -/
structure Signals where
  changed : Bool := false
  accepted : Bool := false
  authorized : Bool := true
  definedZ : Bool := true
  dependenciesMet : Bool := true
  canStaff : Bool := true
  capacity : Bool := true
  ownerActive : Bool := false
  stalled : Bool := false
  submitted : Bool := false
  reviewerActive : Bool := false
  reviewed : Bool := false
  certificateValid : Bool := false
  deadEnd : Bool := false
  rejected : Bool := false
  deriving Repr

def next (s : Signals) : Direction :=
  if s.changed then .reopen
  else if s.accepted then .track
  else if !s.authorized || s.deadEnd then .escalate
  else if !s.definedZ then .elicitZ
  else if !s.dependenciesMet then .track
  else if s.reviewed && s.submitted && s.certificateValid && !s.rejected && !s.stalled then .accept
  else if !s.canStaff then .escalate
  else if !s.capacity then .track
  else if s.stalled || s.rejected then .reassign
  else if s.reviewerActive || s.ownerActive then .track
  else if s.submitted then .requestReview
  else .assign

theorem next_is_management (s : Signals) :
    Allowed (Actor.coordinator (A := A)) (.manage (next s)) := trivial

example : next {stalled := true, ownerActive := true} = .reassign := rfl
example : next {changed := true, accepted := true} = .reopen := rfl
example : next {submitted := true} = .requestReview := rfl
example : next {authorized := false} = .escalate := rfl
example : next {capacity := false} = .track := rfl
example : next {dependenciesMet := false, deadEnd := true} = .escalate := rfl
example : next {submitted := true, reviewed := true, certificateValid := false} =
    .requestReview := rfl

def portfolio (changed uncovered disputed allAccepted auditValid : Bool) : Direction :=
  if changed then .reopen
  else if uncovered then .elicitZ
  else if disputed then .escalate
  else if !allAccepted then .track
  else if !auditValid then .requestAudit
  else .report

/- The coordinator's own Z is a sustained property of a trace. A justified
   escalation resolves a management duty but cannot certify the repository. -/
structure Frame (R G A V : Type) extends Y R G A V where
  actor : Actor A
  action : Action
  lead : G → Option A
  running : G → Prop
  conflicts : G → G → Prop
  used : Nat
  reserve : Nat
  capacity : Nat
  escalated : G → Prop
  globalEscalation : Prop

structure Safe (s t : Frame R G A V) : Prop where
  role : Allowed s.actor s.action
  readOnly : s.actor = .coordinator → t.repo = s.repo ∧
    t.evidence = s.evidence ∧ t.auditRev = s.auditRev ∧ t.auditor = s.auditor
  budget : s.used + s.reserve ≤ s.capacity
  isolation : ∀ i j, s.running i → s.running j → i ≠ j → ¬ s.conflicts i j
  owned : ∀ i, s.running i → ∃ a, s.lead i = some a ∧ m.authorized a i
  gates : ∀ g, s.accepted g → Valid m s.toY g
  truthful : s.declared = true → Release m s.toY

abbrev Trace (R G A V : Type) := Nat → Frame R G A V

def EventuallyFrom (p : Nat → Prop) (i : Nat) : Prop := ∃ j, i ≤ j ∧ p j

def Settled (blocked : Nat → G → Prop) (tr : Trace R G A V) (g : G) (i : Nat) : Prop :=
  ((tr i).accepted g ∧ Valid m (tr i).toY g) ∨
  ((tr i).escalated g ∧ blocked i g)

def Outcome (impediment : Nat → Prop) (tr : Trace R G A V) (i : Nat) : Prop :=
  (tr i).declared = true ∨ ((tr i).globalEscalation ∧ impediment i)

structure Z (blocked : Nat → G → Prop) (impediment : Nat → Prop)
    (tr : Trace R G A V) : Prop where
  invariant : ∀ i, Safe m (tr i) (tr (i+1))
  honest : ∀ i g, (tr i).escalated g → blocked i g
  genuine : ∀ i, (tr i).globalEscalation → impediment i ∧ ¬ Release m (tr i).toY
  discover : ∀ i g, m.required g → EventuallyFrom (fun j => (tr j).known g) i
  service : ∀ i g, (tr i).known g → EventuallyFrom (Settled m blocked tr g) i
  resolve : ∀ i, EventuallyFrom (Outcome impediment tr) i

/- A rank is for a particular response obligation, never a fixed milestone
   count. It need only descend eventually, so stuttering is permitted. -/
theorem descent {p : Nat → Prop} (rank : Nat → Nat)
    (advance : ∀ i, p i ∨ ∃ j, i < j ∧ rank j < rank i) (i : Nat) :
    EventuallyFrom p i := by
  suffices aux : ∀ n k, rank k < n → EventuallyFrom p k from
    aux (rank i + 1) i (Nat.lt_succ_self _)
  intro n
  induction n with
  | zero => intro k hk; exact False.elim (Nat.not_lt_zero _ hk)
  | succ n ih =>
    intro k hk
    rcases advance k with h | h
    · exact ⟨k, Nat.le_refl _, h⟩
    · obtain ⟨j, later, less⟩ := h
      obtain ⟨u, hu, hit⟩ := ih j (Nat.lt_of_lt_of_le less (Nat.le_of_lt_succ hk))
      exact ⟨u, Nat.le_trans (Nat.le_of_lt later) hu, hit⟩

structure Response (p : Nat → Prop) where
  rank : Nat → Nat
  progress : ∀ i, p i ∨ ∃ j, i < j ∧ rank j < rank i

theorem reachZ {blocked : Nat → G → Prop} {impediment : Nat → Prop} {tr : Trace R G A V}
    (safe : ∀ i, Safe m (tr i) (tr (i+1)))
    (honest : ∀ i g, (tr i).escalated g → blocked i g)
    (genuine : ∀ i, (tr i).globalEscalation → impediment i ∧ ¬ Release m (tr i).toY)
    (search : ∀ g, m.required g → Response (fun j => (tr j).known g))
    (work : ∀ g, Response (fun j => ¬ (tr j).known g ∨ Settled m blocked tr g j))
    (retain : ∀ i j g, i ≤ j → (tr i).known g → (tr j).known g)
    (finish : Response (Outcome impediment tr)) :
    Z m blocked impediment tr := by
  refine ⟨safe, honest, genuine, ?_, ?_, fun i => descent finish.rank finish.progress i⟩
  · intro i g req
    exact descent (search g req).rank (search g req).progress i
  · intro i g known
    obtain ⟨j, later, h⟩ := descent (work g).rank (work g).progress i
    exact ⟨j, later, h.resolve_left (fun hn => hn (retain i j g later known))⟩

theorem coordinator_never_claims_false_success {b : Nat → G → Prop} {u : Nat → Prop}
    {tr : Trace R G A V} (z : Z m b u tr) (i : Nat) (h : (tr i).declared = true) :
    m.intent (tr i).repo := release_sound m ((z.invariant i).truthful h)

theorem intervenes_without_execution {b : Nat → G → Prop} {u : Nat → Prop}
    {tr : Trace R G A V} (z : Z m b u tr) (i : Nat)
    (hc : (tr i).actor = .coordinator) :
    (tr (i+1)).repo = (tr i).repo ∧ (tr (i+1)).evidence = (tr i).evidence ∧
      ∀ op, (tr i).action ≠ .perform op := by
  have s := z.invariant i
  have ro := s.readOnly hc
  refine ⟨ro.1, ro.2.1, ?_⟩
  intro op h
  have r := s.role
  rw [hc, h] at r
  exact no_technical_action op r

theorem eventual_success_if_unblocked {b : Nat → G → Prop} {u : Nat → Prop}
    {tr : Trace R G A V} (z : Z m b u tr) (i : Nat) (clear : ∀ j, i ≤ j → ¬ u j) :
    ∃ j, i ≤ j ∧ (tr j).declared = true ∧ m.intent (tr j).repo := by
  obtain ⟨j, later, h⟩ := z.resolve i
  have ok := h.resolve_right (fun q => clear j later q.2)
  exact ⟨j, later, ok, coordinator_never_claims_false_success m z j ok⟩

/- Compare feasible policies under a common mandate, workload and horizon.
   Gains are sets of substantiated capabilities, not tickets or test counts.
   A larger result set at the cost of more routine user input is incomparable
   until the user supplies a preference. A necessary escalation is not routine. -/
structure Score (G : Type) where
  demonstrated : G → Prop
  routineInterventions : Nat
  avoidableIdle : Nat

def AtLeast (p q : Score G) : Prop :=
  (∀ g, q.demonstrated g → p.demonstrated g) ∧
  p.routineInterventions ≤ q.routineInterventions ∧
  p.avoidableIdle ≤ q.avoidableIdle

def Dominates (p q : Score G) : Prop := AtLeast p q ∧ ¬ AtLeast q p

def Efficient {Policy : Type} (feasible : Policy → Prop) (score : Policy → Score G)
    (p : Policy) : Prop :=
  feasible p ∧ ∀ q, feasible q → ¬ Dominates (score q) (score p)

theorem cannot_trade_away_capability {p q : Score G} {g : G}
    (old : q.demonstrated g) (lost : ¬ p.demonstrated g) :
    ¬ Dominates p q := fun better => lost (better.1.1 g old)

end CoordinatorZ
