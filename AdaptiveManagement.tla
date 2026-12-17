---------------------- MODULE AdaptiveManagement ------------------------
EXTENDS Naturals
\* One goal and one type of finding. Clean admission, review and audit are
\* checked separately in Runtime. A credit represents an earlier goal whose
\* last inline correction of this kind was followed by an independent pass.
CONSTANT Bound
VARIABLES attempts, credit, triedHere, signal, decision, age
vars == <<attempts,credit,triedHere,signal,decision,age>>
Signals == {"progress","finding","blocked","needsUser","stalled","pass"}
Init ==
  /\ attempts = 0 /\ credit \in 0..1 /\ triedHere = FALSE
  /\ signal = "pass" /\ decision = "quiet" /\ age = 0

Gain(s) == (IF s = "blocked" THEN 2 ELSE 1) + attempts
Cost == 1 + credit
Hard(s) == s = "needsUser" \/ (triedHere /\ s \notin {"progress","pass"})
Choose(s) ==
  IF Hard(s) THEN "stop"
  ELSE IF s \in {"progress","pass"} THEN "quiet"
  ELSE IF Gain(s) > Cost THEN "consult" ELSE "inline"

Observe(s) ==
  /\ decision # "stop" /\ age < Bound
  /\ age' = age+1 /\ signal' = s /\ decision' = Choose(s)
  /\ attempts' = CASE s = "pass" -> 0
                   [] s = "progress" -> attempts
                   [] OTHER -> attempts+1
  /\ triedHere' = (decision' = "consult")
  /\ credit' = IF s = "pass" /\ decision = "inline" /\ signal = "finding"
               THEN 1 ELSE credit

Stop == decision = "stop" \/ age = Bound
Step == \E s \in Signals : Observe(s)
Next == Step \/ (Stop /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars /\ WF_vars(Step)
Quiet == signal \in {"progress","pass"} => decision = "quiet"
Authority == signal = "needsUser" => decision = "stop"
WorthCost == [][(decision' = "consult") => Gain(signal') > Cost]_vars
FirstFinding == [][(signal' = "finding" /\ attempts = 0 /\ ~triedHere)
                   => decision' = "inline"]_vars
NoRepetition == [][(triedHere /\ signal' \notin {"progress","pass"})
                   => decision' = "stop"]_vars
Bounded == <>Stop
=============================================================================
