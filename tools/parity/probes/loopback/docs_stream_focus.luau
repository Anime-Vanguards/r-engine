-- parity: loopback streaming=legacy
-- Player.ReplicationFocus as its page states it: streaming goes on around the part it names, and around the character's PrimaryPart
-- again once it is nil; StreamOutBehavior LowMemory takes nothing away while memory is not short.
-- members: Player.ReplicationFocus, Enum.StreamOutBehavior.LowMemory
--- server
local function Anchored(Name, X)
	local Part = Instance.new("Part")
	Part.Name = Name
	Part.Anchored = true
	Part.Position = Vector3.new(X, 10, 0)
	Part.Parent = workspace
	return Part
end
Anchored("DocsNear", 60)
local There = Anchored("DocsThere", 2000)
P.meet("ready")
P.meet("looked")
local Player = P.player()
print("ReplicationFocus to start with: " .. tostring(Player.ReplicationFocus))
Player.ReplicationFocus = There
P.meet("moved")
Anchored("DocsLateNear", 80)
Anchored("DocsLateThere", 2030)
P.meet("later")
P.meet("looked later")
Player.ReplicationFocus = nil
P.meet("done")
--- client
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#ReplicationFocus: "When this property is `nil`, it reverts to its default behavior which is to treat the local player's character's `Class.Model.PrimaryPart|PrimaryPart` as the replication focus."
print("by the character: " .. tostring(workspace:WaitForChild("DocsNear", 10) ~= nil))
task.wait(2)
print("2,000 studs away: " .. tostring(workspace:FindFirstChild("DocsThere") ~= nil))
P.meet("looked")
P.meet("moved")
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#ReplicationFocus: "This property sets the part to focus replication around a player."
print("the focus there, the part there: " .. tostring(workspace:WaitForChild("DocsThere", 10) ~= nil))
P.meet("later")
print("a part made there since: " .. tostring(workspace:WaitForChild("DocsLateThere", 10) ~= nil))
task.wait(2)
print("one made by the character since: " .. tostring(workspace:FindFirstChild("DocsLateNear") ~= nil))
-- docs: https://create.roblox.com/docs/reference/engine/enums/StreamOutBehavior: "Only stream out when memory is low."
print("what was by the character: " .. tostring(workspace:FindFirstChild("DocsNear") ~= nil))
P.meet("looked later")
print("the focus nil again, the part by the character: " .. tostring(workspace:WaitForChild("DocsLateNear", 10) ~= nil))
P.meet("done")
