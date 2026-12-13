# Does the Melee Damage actor value round down to a whole point?

Priority: P2
Needs: any save; unattended (console reads); no add-on
Spec: #4363, [actor-values.md](../../spec-notes/actor-values.md) §4 (row 17) and §3.3

The GECK wiki gives Melee Damage as `fAVDMeleeDamageStrengthMult` (0.5) ×
(`fAVDMeleeDamageStrengthOffset` (0) + Strength) [documented: Weapon Damage Formula], so
Strength 3 gives 1.5. Ours uses that value as it is, in `GetAV MeleeDamage` and in melee
damage (`fnv_combat::damage::melee_damage_av`).

#4363 reports that the original reads 1.0 at Strength 3, and asks for a round-down. The
evidence is from probes no catalog in the repository holds, and it reads two ways
[hypothesis: reported in #4363 and #4365]:

- `md(3.0->d=1.0,…)` could mean Strength 3 gives 1.0, or Melee Damage 3.0 becoming 1.0
  after Strength is damaged: the line's other parts use the same `before->after` form.
- A second probe printed `md(1,3,5,6,7,9,10=2.00,3.00,4.00,4.00,5.00,5.00,5.00)`. That fits
  neither 0.5 × Strength nor its round-down (0, 1, 2, 3, 3, 4, 5).

Rounding would change real melee damage at every odd Strength, so ours keeps the wiki's
value until this check answers.

In the original, on the player with no perks, chems or worn items that change Strength or
Melee Damage (read `player.GetPermanentActorValue MeleeDamage` and
`player.GetActorValue MeleeDamage` after each step):

1. `player.SetActorValue Strength <s>` for each Strength 1 to 10.
2. At Strength 6, `player.DamageActorValue Strength 3`, then read both again. Then
   `player.RestoreActorValue Strength 3`.
3. At Strength 3, `player.ModActorValue MeleeDamage 0.5`, read both, then
   `player.ModActorValue MeleeDamage -0.5`.

Report every read with two decimals. If (1) gives 0.5 × Strength, ours is right and #4363
closes as not a bug. If it gives whole numbers, say which (down, nearest, up). If it
gives 2 to 5 as the second probe did, say what else on the player could add to it
(`GetActorValue` against `GetPermanentActorValue`).
