------------------------------ MODULE Cases -------------------------------
EXTENDS CoordinatorZ
\* java -cp tla2tools.jar tlc2.TLC -workers 1 -config Adaptive.cfg Cases.tla
\* Substitute each other .cfg in turn. TLC 2.19, Java 17.
\* Use string identifiers. Goal "join" is intentionally absent from Initial.
\* To adapt, replace Scope, Team, Graph, Owners, ReviewPool, Shared and the
\* authority, reserve, fault and audit settings in a matching configuration.
\* Edges point from a goal to its prerequisites. An empty Writers or Reviewers
\* set makes a goal unstaffable. Reserve is excluded from worker capacity.
Scope == {"a","b","join"}
Team == {"p","q","r"}
Graph == [g \in Goals |-> IF g = "join" THEN {"a","b"} ELSE {}]
Cycle == [g \in Goals |-> CASE g = "a" -> {"b"} [] g = "b" -> {"a"} [] OTHER -> {}]
Owners == [g \in Goals |-> IF g = "b" THEN {"q"} ELSE {"p"}]
ReviewPool == [g \in Goals |-> {"r"}]
SameActor == Owners
Shared == {<<"a","b">>}
NoConflict == {}
MustBlock == <>[](mode = "blocked")
NoFalseBlock == [](mode = "blocked" => audit = <<"failure",rev>>)
MustFinish == <>[](mode = "done")
=============================================================================
