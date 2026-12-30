import KoukanFormal.Water
/-!
What the main theorems rest on: the three axioms of Lean's own logic, and nothing else. The build fails if that changes.
-/
namespace KoukanFormal

/-- info: 'KoukanFormal.energy_step' depends on axioms: [propext, Classical.choice, Quot.sound] -/
#guard_msgs in #print axioms energy_step

/-- info: 'KoukanFormal.energy_lower' depends on axioms: [propext, Classical.choice, Quot.sound] -/
#guard_msgs in #print axioms energy_lower

/-- info: 'KoukanFormal.bounded' depends on axioms: [propext, Classical.choice, Quot.sound] -/
#guard_msgs in #print axioms bounded

/-- info: 'KoukanFormal.IsDrop.dry' does not depend on any axioms -/
#guard_msgs in #print axioms IsDrop.dry

end KoukanFormal
