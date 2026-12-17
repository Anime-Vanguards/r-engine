-- SpawnLocation as Roblox's reference states it (expected/docs_spawn_location.txt names the page): a Part whose
-- Duration "default value ... is 10 seconds" (an int), with the boolean AllowTeamChangeOnTouch, Enabled and Neutral and
-- the BrickColor TeamColor read back as set
-- members: SpawnLocation.Duration
-- not counted (only type, existence, no-error or a read-back): SpawnLocation.AllowTeamChangeOnTouch, SpawnLocation.Enabled, SpawnLocation.Neutral, SpawnLocation.TeamColor
local Spawn = Instance.new("SpawnLocation")
print("classname " .. Spawn.ClassName .. " " .. tostring(Spawn:IsA("Part")) .. " " .. tostring(Spawn:IsA("BasePart")))
print("duration-default " .. P.num(Spawn.Duration) .. " " .. typeof(Spawn.Duration))
for _, Value in { 0, 25, 10 } do
	Spawn.Duration = Value
	print("duration " .. P.num(Value) .. " " .. P.num(Spawn.Duration))
end
for _, Name in { "AllowTeamChangeOnTouch", "Enabled", "Neutral" } do
	Spawn[Name] = true
	local A = Spawn[Name]
	Spawn[Name] = false
	local B = Spawn[Name]
	print(string.lower(Name) .. " " .. typeof(A) .. " " .. tostring(A) .. " " .. tostring(B))
end
Spawn.TeamColor = BrickColor.new("Bright red")
print("teamcolor " .. typeof(Spawn.TeamColor) .. " " .. Spawn.TeamColor.Name)
Spawn.TeamColor = BrickColor.new("Really blue")
print("teamcolor-blue " .. Spawn.TeamColor.Name)
