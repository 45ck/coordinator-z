--------------------------- MODULE CoordinatorZ ---------------------------
EXTENDS Naturals, FiniteSets
\* Finite projection for one mandate. Goals is the model checker's universe,
\* not an oracle available to a real coordinator. Hidden goals are revealed
\* by specialist observations. Exhaustive discovery is an assumption here.
\* Producers and reviewers exchange immutable staged results. Evidence checks
\* model trusted external observations, not the semantic correctness of code.
\* Progress assumes weak fairness, finite work and faults, and at most one
\* revision change. Permanent impediments require escalation. A changed scope
\* or authority can be modeled by starting a new instance.
CONSTANTS Goals, Initial, People, Auditor, Deps, Writers, Reviewers,
          Conflicts, Permitted, Slots, Reserve, CanStall, CanFail, CanChange,
          MayDispute

ASSUME /\ IsFiniteSet(Goals) /\ Initial \subseteq Goals
       /\ IsFiniteSet(People) /\ Auditor \notin People /\ "none" \notin People
       /\ Auditor \notin {"none","failure"}
       /\ Deps \in [Goals -> SUBSET Goals]
       /\ Writers \in [Goals -> SUBSET People]
       /\ Reviewers \in [Goals -> SUBSET People]
       /\ Conflicts \subseteq (Goals \X Goals) /\ Permitted \subseteq Goals
       /\ Slots \in Nat /\ Reserve \in 0..Slots
       /\ CanStall \subseteq Goals /\ CanFail \subseteq Goals
       /\ CanChange \in BOOLEAN /\ MayDispute \in BOOLEAN

\* One slot per active job. Intake and audit use an independent reserved actor.
\* A revision is a frozen input context. Work products are staged separately.
VARIABLES known, phase, lead, peer, artifact, proof, rev, stalled, rejected,
          audit, mode
vars == <<known, phase, lead, peer, artifact, proof, rev, stalled, rejected,
          audit, mode>>
technical == <<artifact, proof, rev, audit>>
Blank == [g \in Goals |-> "none"]
NoStamp == [g \in Goals |-> 2]
NoAudit == <<"none",2>>
Reset(K) == [g \in Goals |-> IF g \in K THEN "open" ELSE "unknown"]
Of(p) == {g \in Goals : phase[g] = p}
Running == Of("building") \cup Of("reviewing")
Busy == {lead[g] : g \in Of("building")} \cup {peer[g] : g \in Of("reviewing")}
Y == Of("accepted")
X == known \ Y
Hidden == Goals \ known
Free == Cardinality(Running) + Reserve < Slots
Separate(g,h) == <<g,h>> \notin Conflicts /\ <<h,g>> \notin Conflicts
Eligible(g) == {p \in Writers[g] : (Reviewers[g] \ {p}) # {}}
Ready(g) == /\ phase[g] = "open" /\ g \in Permitted /\ Deps[g] \subseteq Y
            /\ \A h \in Of("building") : Separate(g,h)
CanStart(g) == Free /\ Ready(g) /\ (Eligible(g) \ Busy) # {}
CanReview(g) == Free /\ phase[g] = "submitted" /\
                (Reviewers[g] \ (Busy \cup {lead[g]})) # {}

Init ==
  /\ known = Initial /\ phase = Reset(Initial) /\ lead = Blank /\ peer = Blank
  /\ artifact = NoStamp /\ proof = NoStamp /\ rev = 0 /\ stalled = {}
  /\ rejected = {} /\ audit = NoAudit /\ mode = "work"

\* A specialist discloses a previously unowned requirement.
Discover(g) ==
  /\ g \in Hidden /\ known' = known \cup {g}
  /\ phase' = [phase EXCEPT ![g] = "open"]
  /\ UNCHANGED <<lead, peer, technical, stalled, rejected, mode>>

Assign(g,p) ==
  /\ CanStart(g) /\ p \in Eligible(g) \ Busy
  /\ phase' = [phase EXCEPT ![g] = "building"]
  /\ lead' = [lead EXCEPT ![g] = p]
  /\ UNCHANGED <<peer, technical, known, stalled, rejected, mode>>

\* A failed lease or a negative review returns the work to the queue.
\* Each injected fault can occur at most once per named goal per trace.
LoseLease(g) ==
  /\ g \in Of("building") /\ g \in CanStall \ stalled
  /\ stalled' = stalled \cup {g}
  /\ phase' = [phase EXCEPT ![g] = "open"]
  /\ UNCHANGED <<known, technical, lead, peer, rejected, mode>>

Produce(g) ==
  /\ g \in Of("building")
  /\ artifact' = [artifact EXCEPT ![g] = rev]
  /\ phase' = [phase EXCEPT ![g] = "submitted"]
  /\ UNCHANGED <<known, lead, peer, proof, rev, stalled, rejected, audit, mode>>

RequestReview(g,p) ==
  /\ CanReview(g) /\ p \in Reviewers[g] \ (Busy \cup {lead[g]})
  /\ peer' = [peer EXCEPT ![g] = p]
  /\ phase' = [phase EXCEPT ![g] = "reviewing"]
  /\ UNCHANGED <<known, lead, technical, stalled, rejected, mode>>

Check(g) ==
  /\ g \in Of("reviewing") /\ artifact[g] = rev
  /\ phase' = [phase EXCEPT ![g] = "checked"]
  /\ proof' = [proof EXCEPT ![g] = rev]
  /\ UNCHANGED <<known, lead, peer, artifact, rev, stalled, rejected, audit, mode>>

Reject(g) ==
  /\ g \in Of("reviewing") /\ g \in CanFail \ rejected
  /\ phase' = [phase EXCEPT ![g] = "open"]
  /\ rejected' = rejected \cup {g}
  /\ artifact' = [artifact EXCEPT ![g] = 2]
  /\ UNCHANGED <<known, lead, peer, proof, rev, stalled, audit, mode>>

Valid(g) ==
  /\ lead[g] \in Writers[g] /\ peer[g] \in Reviewers[g] /\ lead[g] # peer[g]
  /\ artifact[g] = rev /\ proof[g] = rev /\ Deps[g] \subseteq Y
  /\ g \in Permitted

Accept(g) ==
  /\ g \in Of("checked") /\ Valid(g)
  /\ phase' = [phase EXCEPT ![g] = "accepted"]
  /\ UNCHANGED <<known, technical, lead, peer, stalled, rejected, mode>>

RequestAudit ==
  /\ X = {} /\ Hidden = {} /\ mode' = "audit"
  /\ UNCHANGED <<known, phase, lead, peer, technical, stalled, rejected>>

\* A recoverable counterexample invalidates the staged package. A dispute
\* means no authorized technical remedy remains in this scope.
Counterexample(g) ==
  /\ mode = "audit" /\ g \in CanFail \ rejected
  /\ rejected' = rejected \cup {g} /\ mode' = "work"
  /\ phase' = Reset(known) /\ lead' = Blank /\ peer' = Blank
  /\ artifact' = NoStamp /\ proof' = NoStamp /\ audit' = NoAudit
  /\ UNCHANGED <<known, rev, stalled>>

AuditPass ==
  /\ mode = "audit" /\ audit' = <<Auditor,rev>> /\ mode' = "reviewed"
  /\ UNCHANGED <<known, phase, lead, peer, artifact, proof, rev, stalled, rejected>>

AuditFail ==
  /\ MayDispute /\ mode = "audit" /\ mode' = "disputed" /\ audit' = <<"failure",rev>>
  /\ UNCHANGED <<known, phase, lead, peer, artifact, proof, rev, stalled, rejected>>

RepoZ == /\ Y = Goals /\ \A g \in Goals : Valid(g)
         /\ audit = <<Auditor,rev>>

Report ==
  /\ mode = "reviewed" /\ RepoZ /\ mode' = "done"
  /\ UNCHANGED <<known, phase, lead, peer, technical, stalled, rejected>>

DeadEnd ==
  /\ X # {} /\ Hidden = {} /\ Running = {} /\ Of("checked") = {}
  /\ \A g \in X : ~CanStart(g) /\ ~CanReview(g)

Escalate ==
  /\ ((mode = "work" /\ DeadEnd) \/ mode = "disputed")
  /\ mode' = "blocked"
  /\ UNCHANGED <<known, phase, lead, peer, technical, stalled, rejected>>

\* One adversarial context change may interrupt any phase, even after success.
Change ==
  /\ CanChange /\ rev = 0 /\ rev' = 1 /\ mode' = "work"
  /\ phase' = Reset(known) /\ lead' = Blank /\ peer' = Blank
  /\ artifact' = NoStamp /\ proof' = NoStamp /\ audit' = NoAudit
  /\ UNCHANGED <<known, stalled, rejected>>

Manage ==
  \/ /\ mode = "work"
     /\ \/ \E g \in known, p \in People : Assign(g,p) \/ RequestReview(g,p)
        \/ \E g \in known : Accept(g)
        \/ RequestAudit
  \/ Report \/ Escalate
Specialist ==
  \/ /\ mode = "work"
     /\ \E g \in Goals : Discover(g) \/ Produce(g) \/ Check(g) \/ Reject(g)
  \/ AuditPass \/ AuditFail \/ (\E g \in Goals : Counterexample(g))
Environment == Change \/ (mode = "work" /\ \E g \in known : LoseLease(g))
Step == Manage \/ Specialist \/ Environment
Terminal == mode \in {"blocked","done"}
Next == Step \/ (Terminal /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars /\ WF_vars(Step)

RoleBoundary == [][Manage => UNCHANGED technical]_vars
NoStale == [][rev' # rev => (proof' = NoStamp /\ artifact' = NoStamp /\
               audit' = NoAudit /\ mode' = "work" /\ phase' = Reset(known))]_vars
ResourceSafe ==
  /\ Cardinality(Running) + Reserve <= Slots
  /\ Cardinality(Busy) = Cardinality(Running)
  /\ \A i,j \in Of("building") : i # j => Separate(i,j)
EvidenceSafe ==
  /\ known = Goals \ Of("unknown")
  /\ \A g \in known \ Of("open") :
       g \in Permitted /\ Deps[g] \subseteq Y /\ lead[g] \in Writers[g]
  /\ \A g \in Of("reviewing") : peer[g] # lead[g] /\ peer[g] \in Reviewers[g]
  /\ \A g \in Y \cup Of("checked") : Valid(g)
Truthful ==
  /\ (mode = "done" => RepoZ)
  /\ (mode = "blocked" => ~RepoZ /\ (DeadEnd \/ audit = <<"failure",rev>>))
  /\ (mode \in {"audit","reviewed","disputed"} => Y = Goals)
NoAbandonment == \A g \in Goals : (g \in X) ~> (g \in Y \/ mode = "blocked")
Discovery == <>(known = Goals)
Resolution == <>[]Terminal
CoordinatorGoal == RoleBoundary /\ NoStale /\ []ResourceSafe /\ []EvidenceSafe
                   /\ []Truthful /\ NoAbandonment /\ Discovery /\ Resolution
=============================================================================
