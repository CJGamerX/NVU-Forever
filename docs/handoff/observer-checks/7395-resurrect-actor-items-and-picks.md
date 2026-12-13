# What do ResurrectActor 0 and 1 do to a placed actor's items and to a leveled actor's picks?

Priority: P2
Needs: any save with a placed, unimportant NPC in reach (a Goodsprings settler, say);
unattended (console reads) or a person at the keyboard; a screenshot after each raise
for the leveled actor's looks
Spec: #7395, [resurrect.md](../../spec-notes/resurrect.md) §2 and §2a (items)

Ours since #7395:

- `ResurrectActor 0` on a reference created at run time (PlaceAtMe) gives it its
  record's items again, and what scripts gave it is gone. A placed reference keeps the
  older rule: items looted stay taken, items given stay, and its own list is made up
  again. The captures that wiped the items (w6d7_38, and t4b_07 as reported in #7395)
  raised PlaceAtMe actors. rs1 raised placed Ringo, and he kept a given Stimpak. Splitting
  by how the reference came to be is how both are read [hypothesis].
- `ResurrectActor 1` rolls nothing: a leveled actor keeps the pick it had (record, sex,
  looks, items) [hypothesis]. Both captures raised `GSSettlerAAM` (no TPLT, no CNTO), so
  neither shows a leveled pick. The owner's 2026-10-17 note, "resurrect rerolls any level
  list", names no flag.
- The SetAV and AddSpell parts of `ResurrectActor 0` rest on t4b_07, reported in #7395
  and not committed [hypothesis]. Steps 1 and 2 read them again.

In the original:

1. **Placed reference, flag 0.** On the placed NPC: `AddItem Caps 123`,
   `SetAV Variable05 1`, `AddSpell JasonBrightGlowSpell`, then `GetItemCount Caps`,
   `GetAV Variable05`, `IsSpellTarget JasonBrightGlowSpell`. `KillActor`,
   `ResurrectActor 0`, read the three again. Do it once more with an item of its own list
   taken from the corpse before the raise, and read that item's count.
2. **Created reference, flag 0.** The same on `PlaceAtMe GSSettlerAAM 1`.
3. **Leveled actor, both flags.** `PlaceAtMe LvlNCRTrooper 1` (or any leveled actor list).
   Read `GetBaseObject`, `GetIsSex Female`, `GetEquippedObject 5` and a screenshot of
   the face. Then `KillActor` and `ResurrectActor 1`, and read them again. Repeat the
   kill and raise five times with flag 1, then five times with flag 0.

Report every read. Step 1 against step 2 says whether the item reset depends on how the
reference came to be. Step 3 says whether flag 1 keeps the pick (base, sex, weapon and
face the same every time) and whether flag 0 rolls it again.
