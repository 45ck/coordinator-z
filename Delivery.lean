import Lean.Data.Json

/- Executable allocation and release policy. The host observes files, process
   exits and Gate.step. Paths are normalised to case-folded component prefixes
   with a trailing slash before entering this model. -/
namespace Delivery
open Lean

structure Job where
  id : Nat
  needs : List Nat
  owns : List String
  skill : String
  deriving FromJson

structure Agent where
  id : Nat
  skills : List String
  cost : Nat
  wins : Nat
  losses : Nat
  deriving FromJson

structure Batch where
  start : Nat
  limit : Nat
  jobs : List Job
  agents : List Agent
  deriving FromJson

structure Pick where
  job : Nat
  agent : Nat
  owns : List String
  deriving ToJson

def overlaps (xs ys : List String) : Bool :=
  xs.any fun x => ys.any fun y => x.startsWith y || y.startsWith x

def eligible (start : Nat) (used : List Pick) (j : Job) (a : Agent) : Bool :=
  j.needs.all (· < start) && a.skills.contains j.skill && !j.owns.isEmpty &&
  used.all fun p => p.agent != a.id && !(overlaps p.owns j.owns)

-- Smoothed observed utility. One additional session of cost trades off
-- against ten points of predicted first-pass yield on a 100 point scale.
def score (a : Agent) : Int :=
  Int.ofNat (100 * (a.wins + 1) / (a.wins + a.losses + 2)) - 10 * Int.ofNat a.cost

def prefer (old : Option Agent) (a : Agent) : Option Agent :=
  match old with
  | none => some a
  | some b => if score a > score b then some a else old

def schedule (b : Batch) : List Pick := Id.run do
  let mut used : List Pick := []
  for j in b.jobs do
    if used.length >= b.limit || j.id != b.start + used.length then break
    let candidates := b.agents.filter (eligible b.start used j)
    let some a := candidates.foldl prefer none | break
    used := ⟨j.id, a.id, j.owns⟩ :: used
  return used.reverse

-- Check the entire proposed schedule independently of the ranking algorithm.
def valid (b : Batch) (ps : List Pick) : Bool :=
  ps.length <= b.limit && (ps.zipIdx).all fun (p,i) =>
    p.job == b.start + i && b.jobs.any fun j =>
      j.id == p.job && j.owns == p.owns && b.agents.any fun a =>
        a.id == p.agent && eligible b.start (ps.take i) j a

theorem eligible_is_safe (start : Nat) (used : List Pick) (j : Job) (a : Agent)
    (h : eligible start used j a = true) :
    (∀ n ∈ j.needs, n < start) ∧ j.skill ∈ a.skills ∧
    ∀ p ∈ used, p.agent ≠ a.id ∧ overlaps p.owns j.owns = false := by
  simp [eligible] at h
  exact ⟨h.1.1.1, h.1.1.2, h.2⟩

theorem schedule_constraints (b : Batch) (ps : List Pick) (ok : valid b ps = true)
    (p : Pick) (i : Nat) (mem : (p,i) ∈ ps.zipIdx) :
    ps.length ≤ b.limit ∧ p.job = b.start + i ∧
    ∃ j ∈ b.jobs, j.id = p.job ∧ j.owns = p.owns ∧
      ∃ a ∈ b.agents, a.id = p.agent ∧ eligible b.start (ps.take i) j a = true := by
  unfold valid at ok
  rw [Bool.and_eq_true, List.all_eq_true] at ok
  have row := ok.2 (p,i) mem
  exact ⟨by simpa using ok.1, by simpa [and_assoc] using row⟩

structure Test where
  goal : Nat
  digest : String
  passed : Bool
  deriving FromJson

structure Evidence where
  base : String
  head : String
  candidate : String
  artifact : String
  audit : String
  required : Nat
  reviewed : Nat
  checks : List Test
  integration : String
  smoke : String
  deriving FromJson

def ready (e : Evidence) : Bool :=
  !e.base.isEmpty && e.base == e.head && !e.candidate.isEmpty &&
  e.candidate == e.artifact && e.audit == e.artifact &&
  e.integration == e.artifact && e.smoke == e.artifact &&
  0 < e.required && e.required <= e.reviewed &&
  (List.range e.required).all fun i => e.checks.any fun t =>
    t.goal == i && t.digest == e.artifact && t.passed

theorem fresh_release (e : Evidence) (h : ready e = true) :
    e.base = e.head ∧ e.candidate = e.artifact ∧ e.audit = e.artifact ∧
    e.integration = e.artifact ∧ e.smoke = e.artifact ∧
    0 < e.required ∧ e.required ≤ e.reviewed := by
  simp [ready] at h
  obtain ⟨⟨⟨⟨⟨⟨⟨⟨⟨_, a⟩, _⟩, b⟩, c⟩, d⟩, f⟩, g⟩, i⟩, _⟩ := h
  exact ⟨a,b,c,d,f,g,i⟩

theorem no_unchecked_goal (e : Evidence) (h : ready e = true) (i : Nat)
    (hi : i < e.required) :
    ∃ t ∈ e.checks, t.goal = i ∧ t.digest = e.artifact ∧ t.passed = true := by
  simp [ready] at h
  simpa [and_assoc] using h.2 i hi

structure Measurement where
  baseline : Nat
  observed : Nat
  factor : Nat
  higher : Bool
  digest : String
  deriving FromJson

def improves (m : Measurement) : Bool :=
  0 < m.baseline && 0 < m.observed && 0 < m.factor &&
    (if m.higher then m.baseline * m.factor <= m.observed
     else m.observed * m.factor <= m.baseline)

def meets (e : Evidence) (n : Nat) (ms : List Measurement) : Bool :=
  ready e && ms.length == n && ms.all (fun m => m.digest == e.artifact && improves m)

theorem threshold (e : Evidence) (n : Nat) (ms : List Measurement)
    (h : meets e n ms = true) (m : Measurement) (hm : m ∈ ms) :
    ready e = true ∧ ms.length = n ∧ m.digest = e.artifact ∧
    (if m.higher then m.baseline * m.factor ≤ m.observed
     else m.observed * m.factor ≤ m.baseline) := by
  simp only [meets, Bool.and_eq_true, beq_iff_eq, List.all_eq_true] at h
  obtain ⟨hd,hp⟩ := h.2 m hm
  refine ⟨h.1.1, h.1.2, hd, ?_⟩
  cases hh : m.higher <;> simp [improves, hh] at hp ⊢ <;> exact hp.2

example : improves ⟨2,1999,1000,true,"D"⟩ = false := by decide
example : improves ⟨2,2000,1000,true,"D"⟩ = true := by decide
example : improves ⟨5000,5,1000,false,"D"⟩ = true := by decide
example : improves ⟨0,5,1000,true,"D"⟩ = false := by decide

def respond (line : String) : Except String Json := do
  let q ← Json.parse line
  if let .ok raw := q.getObjVal? "batch" then
    let b : Batch ← fromJson? raw
    let ps := schedule b
    unless valid b ps do throw "invalid schedule"
    return toJson ps
  if let .ok raw := q.getObjVal? "measure" then
    return toJson (improves (← fromJson? raw))
  let r ← q.getObjVal? "release"
  let e : Evidence ← fromJson? r
  return toJson (meets e (← r.getObjValAs? Nat "targets") (← r.getObjValAs? (List Measurement) "measures"))

end Delivery

def main : IO Unit := do
  let input ← IO.getStdin
  let output ← IO.getStdout
  repeat
    let line ← input.getLine
    if line.isEmpty then break
    let .ok result := Delivery.respond line | throw (IO.userError "denied")
    output.putStrLn result.compress
    output.flush
