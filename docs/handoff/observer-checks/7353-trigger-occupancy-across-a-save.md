# Does loading a save made inside a trigger run its OnTriggerEnter again?

Priority: P2
Needs: a save made inside NellisArtilleryActivatorREF before VMS15 starts; unattended
(a console read after the load) or a person at the keyboard (walking out of the field)
Spec: #7353, [level-design.md](../../spec-notes/level-design.md) §13

Ours keeps who is inside each trigger with the save (`script_trigger::SAVE_HOOK`), so a
player saved inside one is not entered into it again on load. Before that,
NellisArtilleryScript (SCPT 0x000FF29C) counted a player saved inside its field twice, and
its barrage outlasted Volare! [observed: smoke nellis-artillery-load-inside with and
without the change]. Whether the original keeps the occupancy across a save is not known
[hypothesis].

In the original: stand inside NellisArtilleryActivatorREF (0x000FF806, about
(28955, 121500)) before VMS15 starts and save. Load, then read
`NellisArtilleryActivatorREF.ActorCount`, or watch whether the shelling stops once the
player walks out north past y 124200.

Report ActorCount after the load and whether the shelling stops on leaving. ActorCount 1
and the shelling stopping confirm ours; 2, or shells following the player, mean the
original enters again and our save keeps a state it does not [hypothesis].
