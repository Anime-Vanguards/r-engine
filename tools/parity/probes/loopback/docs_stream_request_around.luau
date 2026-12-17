-- parity: loopback streaming=legacy
-- Player:RequestStreamAroundAsync as its page states it: the server's call has the parts around a position stream to the player, its character
-- staying where it is.
-- members: Player:RequestStreamAroundAsync
--- server
for Name, X in { DocsThere = 2000, DocsElsewhere = 6000 } do
	local Part = Instance.new("Part")
	Part.Name = Name
	Part.Anchored = true
	Part.Position = Vector3.new(X, 10, 0)
	Part.Parent = workspace
end
P.meet("ready")
P.meet("looked")
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#RequestStreamAroundAsync: "requests that the server stream to the player regions (parts and terrain) around the specified **X**, **Y**, **Z** location in the 3D world."
print("returns: " .. select("#", P.player():RequestStreamAroundAsync(Vector3.new(2000, 10, 0), 5)) .. " values")
P.meet("asked")
P.meet("done")
--- client
P.meet("ready")
task.wait(3)
print("2,000 studs away: " .. tostring(workspace:FindFirstChild("DocsThere") ~= nil))
P.meet("looked")
P.meet("asked")
print("after the request: " .. tostring(workspace:WaitForChild("DocsThere", 5) ~= nil))
print("where nothing was requested: " .. tostring(workspace:FindFirstChild("DocsElsewhere") ~= nil))
P.meet("done")
