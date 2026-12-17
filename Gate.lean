import Init

/- The process owns the state. The trusted dispatcher supplies a unique,
   increasing session number, role, observation and digest for each event.
   All specialists run serially. Approval is scoped to one immutable candidate. -/
namespace Gate

inductive Phase where
  | survey | plan | build | review | audit | direct | done | blocked
  deriving DecidableEq, Repr

structure Stamp where
  goal : Nat
  reviewer : Nat
  digest : String
  deriving Repr

/- Management cost uses session units. This is a deterministic estimate,
   not a causal claim about a model. A first actionable finding goes directly
   to the specialist. Evidence of repeated failure increases the estimated
   value of a fresh diagnosis. A useful prior fix earns one unit of credit. -/
inductive Action where
  | quiet | inlineHint | consult | stop
  deriving DecidableEq, Repr

structure Signal where
  mandatory : Bool
  productive : Bool
  repeats : Nat
  credit : Nat
  stuck : Bool
  exhausted : Bool

def gain (x : Signal) : Nat := (if x.stuck then 2 else 1) + x.repeats
def cost (x : Signal) : Nat := 1 + min 1 x.credit

def decideAction (x : Signal) : Action :=
  if x.mandatory || x.exhausted then .stop
  else if x.productive then .quiet
  else if gain x > cost x then .consult
  else .inlineHint

theorem no_meeting_for_progress (x : Signal) (p : x.productive = true)
    (a : x.mandatory = false) (b : x.exhausted = false) :
    decideAction x = .quiet := by simp [decideAction, a, b, p]

theorem intervention_worth_cost (x : Signal) (h : decideAction x = .consult) :
    cost x < gain x := by
  unfold decideAction at h
  split at h
  · contradiction
  · split at h
    · contradiction
    · split at h
      · assumption
      · contradiction

theorem hard_limit (x : Signal) (h : x.mandatory = true) :
    decideAction x = .stop := by simp [decideAction, h]

theorem no_meeting_on_tie (x : Signal) (h : gain x = cost x) :
    decideAction x ≠ .consult := by
  intro a
  have l := intervention_worth_cost x a
  rw [h] at l
  exact Nat.lt_irrefl _ l

structure Attempt where
  goal : Nat
  cue : String
  digest : String
  consulted : Bool
  deriving Repr

structure State where
  phase : Phase := .survey
  count : Nat := 0
  index : Nat := 0
  lastProducer : Nat := 0
  session : Nat := 0
  digest : String := ""
  approvals : List Stamp := []
  retry : Phase := .build
  repair : Bool := false
  hint : String := "define"
  attempts : List Attempt := []
  wins : List String := []
  deriving Repr

structure Event where
  id : Nat
  role : Phase
  outcome : String
  digest : String
  size : Nat
  deriving Repr

def name : Phase → String
  | .survey => "survey"
  | .plan => "plan"
  | .direct => "direct"
  | .build => "build"
  | .review => "review"
  | .audit => "audit"
  | .done => "done"
  | .blocked => "blocked"

def live (s : State) (e : Event) : Bool :=
  e.id == s.session+1 && e.role == s.phase && s.phase != .done &&
  s.phase != .blocked && e.digest != "" &&
  (s.phase == .build || s.phase == .survey || s.digest == e.digest)

def covered (s : State) (e : Event) (i : Nat) : Bool :=
  s.approvals.any fun a => a.goal == i && a.digest == e.digest &&
    a.reviewer == s.session - s.count + i + 1 && s.lastProducer < a.reviewer && a.reviewer < e.id

def accepts (s : State) (e : Event) : Bool :=
  live s e && s.phase == .audit && e.outcome == "pass" &&
  s.count > 0 && s.index == s.count && s.digest == e.digest &&
  s.lastProducer > 0 && e.id > s.lastProducer && (List.range s.count).all (covered s e)

def finding (o : String) : Bool :=
  ["revise", "narrow", "planning", "assumption", "overbuilt", "paperwork"].contains o

def feedback (s : State) (e : Event) (cue : String) (target : Phase) : State :=
  let same := s.attempts.filter (fun a => a.goal == s.index && a.cue == cue)
  let stalled := same.any (fun a => a.digest == e.digest && a.consulted)
  let hard := e.outcome == "needs_user" || s.phase == .direct || s.phase == .plan
  let productive := e.outcome == "progress" && s.digest != e.digest
  let sig : Signal := ⟨hard, productive, same.length, (s.wins.filter (· == cue)).length,
      e.outcome == "blocked", stalled && !productive⟩
  let action := decideAction sig
  let entry : Attempt := ⟨s.index, cue, e.digest, action == .consult⟩
  let t : State := {s with session := e.id, digest := e.digest, retry := target, approvals := [], hint := cue, repair := (s.repair || ((s.phase == Phase.review) && (target == Phase.build))), attempts := entry :: s.attempts}
  match action with
  | .stop => {t with phase := .blocked}
  | .quiet => {s with session := e.id, digest := e.digest, hint := "continue"}
  | .consult => {t with phase := .direct}
  | .inlineHint => {t with phase := target, index := if target == Phase.review then 0 else s.index}

def route (s : State) (e : Event) : Option State :=
  let t := {s with session := e.id, digest := e.digest, hint := "none"}
  if e.outcome == "needs_user" then some {t with phase := .blocked}
  else if e.outcome == "blocked" then
    some (feedback s e ("blocked-" ++ name s.phase) (if s.phase == .audit then .review else s.phase))
  else match s.phase, e.outcome with
  | .survey, "ready" =>
    if e.size > 0 then some {t with phase := .build, count := e.size, hint := "own"}
    else some {t with phase := .plan}
  | .plan, "plan" =>
    if 0 < e.size then some {t with phase := .build, count := e.size, hint := "own"} else none
  | .build, "progress" => some (feedback s e "stalled" .build)
  | .build, "built" =>
    if s.index >= s.count then none
    else if !s.repair && s.index+1 < s.count then
      some {t with lastProducer := e.id, index := s.index+1, approvals := [], hint := "own"}
    else some {t with phase := .review, lastProducer := e.id, index := 0, approvals := [], repair := false}
  | .review, "pass" =>
    if e.id <= s.lastProducer || s.index >= s.count then none
    else
      let a : Stamp := ⟨s.index, e.id, e.digest⟩
      let win := (s.attempts.find? (fun x => x.goal == s.index && finding x.cue)).toList
      let credit := (win.filter (fun x => !x.consulted)).map (·.cue)
      some {t with index := s.index+1, approvals := a :: s.approvals, wins := credit ++ s.wins, attempts := s.attempts.filter (fun x => x.goal != s.index), phase := if s.index+1 == s.count then .audit else .review}
  | .review, out =>
    if finding out then some (feedback s e out .build) else none
  | .audit, "gap" =>
    if e.size == 1 then some {t with phase := .build, index := s.count, count := s.count+1, hint := "gap", approvals := []}
    else none
  | .direct, "redirect" =>
    if s.retry == .review then some {t with phase := .review, approvals := [], index := 0, hint := "redirect"}
    else if s.retry == .build || s.retry == .survey then some {t with phase := s.retry, hint := "redirect"}
    else none
  | _, _ => none

theorem immediate_escalation (s : State) (e : Event) (h : e.outcome = "needs_user") :
    (route s e).map State.phase = some .blocked := by simp [route, h]

theorem survey_can_skip_planning (s : State) (e : Event) (h : s.phase = .survey)
    (r : e.outcome = "ready") (n : 0 < e.size) :
    (route s e).map State.phase = some .build := by simp [route, h, r, n]

theorem continue_without_director (s : State) (e : Event) (h : s.phase = .build)
    (r : e.outcome = "progress") (n : s.digest ≠ e.digest) :
    (route s e).map State.phase = some .build := by
  simp [route, feedback, decideAction, h, r, n]

def step (s : State) (e : Event) : Option State :=
  if live s e then
    if accepts s e then some {s with phase := .done, session := e.id, hint := "none"}
    else do
      let u ← route s e
      if u.phase == .done then none else some u
  else none

theorem done_requires_audit (s : State) (e : Event) (u : State)
    (h : step s e = some u) (hd : u.phase = .done) :
    accepts s e = true := by
  unfold step at h
  split at h
  · rename_i l
    split at h
    · assumption
    · cases hr : route s e with
      | none => simp [hr] at h
      | some t =>
        by_cases ht : t.phase = .done
        · simp [hr, ht] at h
        · simp [hr, ht] at h
          subst u
          contradiction
  · cases h

theorem audit_conditions (s : State) (e : Event) (h : accepts s e = true) :
    s.phase = .audit ∧ e.outcome = "pass" ∧ 0 < s.count ∧
    s.index = s.count ∧ s.digest = e.digest ∧ s.lastProducer < e.id := by
  simp [accepts] at h
  obtain ⟨⟨⟨⟨⟨⟨⟨_, a⟩, b⟩, c⟩, d⟩, f⟩, _⟩, i⟩ := h.1
  exact ⟨a,b,c,d,f,i⟩

theorem every_goal_reviewed (s : State) (e : Event) (u : State)
    (h : step s e = some u) (hd : u.phase = .done) (i : Nat) (hi : i < s.count) :
    ∃ a ∈ s.approvals, a.goal = i ∧ a.digest = e.digest ∧
      a.reviewer = s.session - s.count + i + 1 ∧ s.lastProducer < a.reviewer ∧ a.reviewer < e.id := by
  have ok := done_requires_audit s e u h hd
  simp [accepts] at ok
  have stamp := ok.2 i hi
  simpa [covered, and_assoc] using stamp

theorem cannot_skip_role (s : State) (e : Event) (h : e.role ≠ s.phase) :
    step s e = none := by simp [step, live, h]

theorem stale_review (s : State) (e : Event) (r : s.phase = .review)
    (h : s.digest ≠ e.digest) : step s e = none := by simp [step, live, r, h]

def parse (line : String) : Option Event := do
  let [i, r, o, d, n] := line.trim.splitOn " " | none
  let role ← [Phase.survey, .plan, .build, .review, .audit, .direct].find? (fun p => name p == r)
  return ⟨← i.toNat?, role, o, d, ← n.toNat?⟩

def showState (s : State) := s!"{name s.phase} {s.index} {s.count} {s.session} {s.hint}"

end Gate

def main : IO Unit := do
  let input ← IO.getStdin
  let output ← IO.getStdout
  let mut s : Gate.State := {}
  repeat
    output.putStrLn (Gate.showState s)
    output.flush
    let line ← input.getLine
    if line.isEmpty then break
    let some e := Gate.parse line | throw (IO.userError "invalid event")
    let some t := Gate.step s e | throw (IO.userError "transition denied")
    s := t
