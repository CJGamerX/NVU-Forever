# Does MoveTo show a disabled actor again?

Priority: P2
Needs: any save with an unimportant NPC in view (a Goodsprings settler, say); unattended
(console reads) or a person at the keyboard; a screenshot after each MoveTo
Spec: #7636, [activators.md](../../spec-notes/activators.md) (`IsAnimPlaying`)

In Operation Anchorage (TTW), the end script of DLC02MontgomeryInitiallyLeaves (PACK
0x000018CA of Anchorage.esm) disables Sergeant Montgomery (DLC02MontgomeryRef, ACHR
0x000015F1) after the briefing, and no script unit in the load order enables him again.
The vent trigger's script (DLC02OA2MontgomeryAppearsTriggerScript, SCPT 0x000019E2) only
`MoveTo`s him and has him `PlayIdle LooseDLCAnchJumpDown` [observed: `fnvtool script
decompile` over TTW's 18-plugin load order, every unit naming 0x070015F1; record names
from `fnvtool esm inventory Anchorage.esm`. TTW's override of quest 0x000014F6 also
disables him at stage 60]. The quest has him drop out of the vent there, so something
shows him again in the original, perhaps the MoveTo [hypothesis]. Ours keeps a disabled
reference disabled through MoveTo (`functions/refs.rs`).

In the original, on the NPC in view:

- (a) `<ref>.Disable`, then read `<ref>.GetDisabled`.
- (b) `<ref>.MoveTo player 200 0 0`, then read `GetDisabled` at once and after 1 s, and
  say whether the NPC is drawn there.
- (c) The same as (b), but `<ref>.PlayIdle` any idle right after the MoveTo (as the vent
  trigger does), and read `<ref>.IsAnimPlaying SpecialIdle` while the idle should play.
- (d) On an enabled NPC, `PlayIdle` an idle and read `IsAnimPlaying SpecialIdle` during
  it and after it ends (ours: 1 then 0, since #7636).

Report each read and whether the NPC is drawn. If MoveTo enables the actor in (b), a
follow-up issue makes ours do the same; if it stays disabled, something else brings
Montgomery out in the original [hypothesis].
