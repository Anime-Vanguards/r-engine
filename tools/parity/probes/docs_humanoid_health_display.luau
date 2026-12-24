-- parity-page: physics group="Documented: humanoids and seats"
-- When a humanoid's health bar shows unless a script says otherwise: only when it is damaged
local Made = Instance.new("Humanoid")
-- docs: https://create.roblox.com/docs/reference/engine/classes/Humanoid#HealthDisplayType: "By default, this property is set to DisplayWhenDamaged, which makes the health bar only display when a humanoid's Health is less than its MaxHealth."
print("HealthDisplayType", Made.HealthDisplayType, Made.HealthDisplayType == Enum.HumanoidHealthDisplayType.DisplayWhenDamaged)
