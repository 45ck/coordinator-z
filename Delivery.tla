---------------------------- MODULE Delivery ----------------------------
EXTENDS Naturals, FiniteSets
\* Independent producers 1 and 2 feed a dependent integrator 3.
\* Model a wave as a partial matching. Merge only its completed members.
CONSTANT Capacity, Repairs, Reliable
Jobs == 1..3
People == 1..2
Needs(j) == IF j = 3 THEN {1,2} ELSE {}
Skill(p,j) == j = 3 \/ p = j
Paths(j) == IF j = 3 THEN {"a","b"} ELSE IF j = 1 THEN {"a"} ELSE {"b"}
VARIABLES merged, live, rev, checked, audit, integrated, smoke, left, phase
vars == <<merged,live,rev,checked,audit,integrated,smoke,left,phase>>
Open == phase = "open"
Terminal == phase \in {"released","blocked"}
NoEvidence == /\ checked = {} /\ audit = 0 /\ integrated = 0 /\ smoke = 0
Init == /\ merged = {} /\ live = {} /\ rev = 0 /\ NoEvidence
        /\ left = Repairs /\ phase = "open"
Start(p,j) ==
    /\ Open /\ j \in Jobs \ merged /\ Needs(j) \subseteq merged
    /\ Skill(p,j) /\ Cardinality(live) < Capacity
    /\ \A a \in live : a[1] # p /\ Paths(a[2]) \cap Paths(j) = {}
    /\ live' = live \cup {<<p,j>>}
    /\ UNCHANGED <<merged,rev,checked,audit,integrated,smoke,left,phase>>
Merge(a) ==
    /\ Open /\ a \in live
    /\ live' = live \ {a} /\ merged' = merged \cup {a[2]}
    /\ rev' = rev + 1 /\ checked' = {} /\ audit' = 0 /\ integrated' = 0 /\ smoke' = 0
    /\ UNCHANGED <<left,phase>>
Test(j) ==
    /\ Open /\ merged = Jobs /\ j \notin checked
    /\ checked' = checked \cup {j}
    /\ UNCHANGED <<merged,live,rev,audit,integrated,smoke,left,phase>>
Audit ==
    /\ Open /\ checked = Jobs /\ audit = 0 /\ audit' = rev
    /\ UNCHANGED <<merged,live,rev,checked,integrated,smoke,left,phase>>
Integrate ==
    /\ Open /\ audit = rev /\ rev > 0 /\ integrated = 0 /\ integrated' = rev
    /\ UNCHANGED <<merged,live,rev,checked,audit,smoke,left,phase>>
Smoke ==
    /\ Open /\ integrated = rev /\ rev > 0 /\ smoke = 0 /\ smoke' = rev
    /\ UNCHANGED <<merged,live,rev,checked,audit,integrated,left,phase>>
Repair ==
    /\ Open /\ ~Reliable /\ merged = Jobs /\ checked # {} /\ left > 0
    /\ merged' = {1,2} /\ left' = left - 1 /\ checked' = {} /\ audit' = 0 /\ integrated' = 0 /\ smoke' = 0
    /\ UNCHANGED <<live,rev,phase>>
Finish(result) ==
    /\ Open /\ phase' = result
    /\ UNCHANGED <<merged,live,rev,checked,audit,integrated,smoke,left>>
Release ==
    /\ rev > 0 /\ smoke = rev /\ integrated = rev /\ audit = rev
    /\ checked = Jobs /\ merged = Jobs /\ Finish("released")
Next ==
    \/ \E p \in People, j \in Jobs : Start(p,j)
    \/ \E a \in live : Merge(a)
    \/ \E j \in Jobs : Test(j)
    \/ Audit \/ Integrate \/ Smoke \/ Repair \/ Release
    \/ (~Reliable /\ Finish("blocked"))
    \/ (Terminal /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)
Allocation ==
    /\ Cardinality(live) <= Capacity
    /\ \A a \in live :
        /\ Skill(a[1],a[2]) /\ a[2] \notin merged /\ Needs(a[2]) \subseteq merged
        /\ \A b \in live \ {a} : a[1] # b[1] /\ Paths(a[2]) \cap Paths(b[2]) = {}
    /\ \A j \in merged : Needs(j) \subseteq merged
Fresh ==
    /\ (merged # Jobs => NoEvidence)
    /\ \A v \in {audit,integrated,smoke} : v = 0 \/ v = rev
    /\ (phase = "released" => (rev > 0 /\ checked = Jobs /\ merged = Jobs
                              /\ live = {} /\ audit = rev /\ integrated = rev /\ smoke = rev))
Responds == <>Terminal
Success == <>(phase = "released")
=============================================================================
