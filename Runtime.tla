------------------------------ MODULE Runtime ------------------------------
EXTENDS Naturals
\* Finite projection of the serial protocol. Session numbers replace digests.
\* A step represents a completed invocation. An invocation with no trustworthy
\* answer stops the host without advancing. Budget exhaustion suspends replay.
CONSTANTS Limit, MaxGoals
\* Consultation is abstracted as a choice here. AdaptiveManagement constrains it.
VARIABLES phase, session, n, i, stamp, producer, retry, repair, auditor
vars == <<phase, session, n, i, stamp, producer, retry, repair, auditor>>
Empty == [k \in 1..MaxGoals |-> 0]
Init ==
  /\ phase = "survey" /\ session = 0 /\ n = 0 /\ i = 1 /\ stamp = Empty
  /\ producer = 0 /\ retry = "build" /\ repair = FALSE /\ auditor = 0
Ready ==
  /\ phase = "survey" /\ n' \in 0..MaxGoals
  /\ phase' = IF n' = 0 THEN "plan" ELSE "build"
  /\ UNCHANGED <<i,stamp,producer,retry,repair,auditor>>
Plan ==
  /\ phase = "plan" /\ n' \in 1..MaxGoals /\ phase' = "build"
  /\ UNCHANGED <<i,stamp,producer,retry,repair,auditor>>
Build ==
  /\ phase = "build" /\ i \in 1..n /\ producer' = session+1 /\ stamp' = Empty
  /\ phase' = IF i < n /\ ~repair THEN "build" ELSE "review"
  /\ i' = IF i < n /\ ~repair THEN i+1 ELSE 1
  /\ repair' = FALSE /\ UNCHANGED <<n,retry,auditor>>
Review ==
  /\ phase = "review" /\ i \in 1..n
  /\ stamp' = [stamp EXCEPT ![i] = session+1] /\ i' = i+1
  /\ phase' = IF i = n THEN "audit" ELSE "review"
  /\ UNCHANGED <<n,producer,retry,repair,auditor>>
Discover ==
  /\ phase = "audit" /\ n < MaxGoals /\ n' = n+1 /\ i' = n+1
  /\ phase' = "build" /\ retry' = "build" /\ stamp' = Empty
  /\ UNCHANGED <<producer,repair,auditor>>
Reject ==
  /\ phase = "review" /\ phase' \in {"build","direct","blocked"}
  /\ retry' = "build" /\ repair' = TRUE /\ stamp' = Empty
  /\ UNCHANGED <<n,i,producer,auditor>>
Progress ==
  /\ phase = "build" /\ phase' = "build"
  /\ UNCHANGED <<n,i,stamp,producer,retry,repair,auditor>>
Redirect ==
  /\ phase = "direct"
  /\ LET check == retry \in {"audit","review"} IN
       /\ phase' = IF check THEN "review" ELSE retry
       /\ i' = IF check THEN 1 ELSE i
       /\ stamp' = IF check THEN Empty ELSE stamp
  /\ UNCHANGED <<n,producer,retry,repair,auditor>>
Obstacle ==
  /\ phase' \in (IF phase \in {"plan","direct"} THEN {"blocked"} ELSE {"direct","blocked"})
  /\ retry' = (IF phase = "audit" THEN "review" ELSE phase)
  /\ UNCHANGED <<n,i,stamp,producer,repair,auditor>>
Certify ==
  /\ phase = "audit" /\ n > 0 /\ i = n+1 /\ producer > 0
  /\ \A k \in 1..n : stamp[k] = session - n + k /\ producer < stamp[k]
  /\ auditor' = session+1 /\ phase' = "done"
  /\ UNCHANGED <<n,i,stamp,producer,retry,repair>>
Terminal == session = Limit \/ phase \in {"done","blocked"}
Advance ==
  /\ ~Terminal /\ session' = session+1
  /\ (Progress \/ Ready \/ Plan \/ Build \/ Review \/ Discover \/ Reject \/ Redirect \/ Obstacle \/ Certify)
Next == Advance \/ (Terminal /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars /\ WF_vars(Advance)
NoTechnicalWork ==
  [][(phase \in {"plan","direct"}) =>
      (UNCHANGED <<producer,auditor>> /\ (stamp' = stamp \/ stamp' = Empty))]_vars
Checked == phase = "done" =>
  /\ n > 0 /\ producer > 0 /\ auditor = session
  /\ \A k \in 1..n : producer < stamp[k] /\ stamp[k] < auditor
  /\ \A k,j \in 1..n : k # j => stamp[k] # stamp[j]
NoEarlyAudit == phase = "audit" => \A k \in 1..n : stamp[k] > producer
NoReuse == [][producer' # producer => stamp' = Empty]_vars
StopsOrPauses == <>Terminal
=============================================================================
