import Gate

/- Coordinator Z, mathematical guides. Run from the repository root.
   lean -o Gate.olean Gate.lean
   LEAN_PATH=. lean docs/guides/WorkedExamples.lean
   PowerShell: $env:LEAN_PATH = (Get-Location).Path
   Then: lean docs/guides/WorkedExamples.lean
   The examples use synthetic digest labels. No model or network is needed. -/
namespace WorkedExamples
open Gate

-- Guide 1, pages 2-3. The earlier attempt count excludes this finding.
def findingAt (r c : Nat) : Signal where
  mandatory := false
  productive := false
  repeats := r
  credit := c
  stuck := false
  exhausted := false

-- This covers every ordinary finding, including counts beyond the table.
theorem consult_iff (r c : Nat) :
    decideAction (findingAt r c) = .consult ↔ min 1 c < r := by
  simp [decideAction, findingAt, gain, cost]

example : decideAction (findingAt 0 0) = .inlineHint := by decide
example : decideAction (findingAt 1 0) = .consult := by decide
example : decideAction (findingAt 1 1) = .inlineHint := by decide
example : decideAction (findingAt 2 1) = .consult := by decide
example : decideAction {findingAt 2 0 with exhausted := true} = .stop := by decide
example : decideAction {findingAt 2 0 with productive := true} = .quiet := by decide
example : decideAction {findingAt 0 0 with stuck := true} = .consult := by decide

-- Starting from the empty gate, replay actual transitions rather than
-- constructing a final State by hand. Every invalid step propagates none.
def replay (es : List Event) : Option State :=
  es.foldl (fun state event => state.bind (fun s => step s event)) (some {})

def phase (es : List Event) := (replay es).map State.phase

-- Guide 1, page 4. A first finding needs no director, a repeat does.
def first : List Event :=
  [⟨1, .survey, "ready", "A", 1⟩, ⟨2, .build, "built", "B", 0⟩,
   ⟨3, .review, "narrow", "B", 0⟩]
def again := first ++ [⟨4, .build, "built", "C", 0⟩, ⟨5, .review, "narrow", "C", 0⟩]
def afterAdvice := again ++ [⟨6, .direct, "redirect", "C", 0⟩]
example : phase first = some .build := by decide
example : phase again = some .direct := by decide
example : phase (afterAdvice ++ [⟨7, .build, "built", "C", 0⟩,
    ⟨8, .review, "narrow", "C", 0⟩]) = some .blocked := by decide
example : phase (afterAdvice ++ [⟨7, .build, "built", "D", 0⟩,
    ⟨8, .review, "pass", "D", 0⟩, ⟨9, .audit, "pass", "D", 0⟩]) = some .done := by decide

-- Guide 2, pages 1-2. Even testing every input ID once is stronger than
-- comparing totals. Quantifying over all IDs also excludes extra orders.
def recoveredExactly (input output : List Nat) : Prop :=
  ∀ k : Nat, output.count k = if k ∈ input then 1 else 0

theorem totals_can_hide_loss :
    [41, 42].length = [41, 41].length ∧ ¬ recoveredExactly [41, 42] [41, 41] := by
  refine ⟨rfl, fun h => ?_⟩
  have missing := h 42
  simp at missing

-- Guide 2, pages 3-4. An audit finds a gap. Both goals must be checked on C.
def repair : List Event :=
  [⟨1, .survey, "ready", "A", 1⟩, ⟨2, .build, "built", "B", 0⟩,
   ⟨3, .review, "pass", "B", 0⟩, ⟨4, .audit, "gap", "B", 1⟩,
   ⟨5, .build, "built", "C", 0⟩]
def one := repair ++ [⟨6, .review, "pass", "C", 0⟩]
def both := one ++ [⟨7, .review, "pass", "C", 0⟩]
example : phase (repair ++ [⟨6, .review, "pass", "B", 0⟩]) = none := by decide
example : phase (one ++ [⟨7, .audit, "pass", "C", 0⟩]) = none := by decide
example : phase both = some .audit := by decide
example : phase (both ++ [⟨8, .audit, "pass", "B", 0⟩]) = none := by decide
example : phase (both ++ [⟨8, .audit, "pass", "C", 0⟩]) = some .done := by decide
example : phase (both ++ [⟨8, .audit, "needs_user", "C", 0⟩]) = some .blocked := by decide
end WorkedExamples
