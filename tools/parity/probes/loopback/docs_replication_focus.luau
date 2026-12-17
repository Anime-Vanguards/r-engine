-- parity: loopback streaming=default
-- Player:AddReplicationFocus and RemoveReplicationFocus as Roblox's reference states them (expected/loopback/docs_replication_focus.txt
-- names the page), in a place with streaming on: "streaming can occur around multiple locations, not just the location of
-- Player.ReplicationFocus"; removing one takes back "a replication focus previously added"; from a LocalScript each "has no effect"
-- members: Player:AddReplicationFocus, Player:RemoveReplicationFocus
--- server
local Player = P.player()
local function New(Name, X)
	local Part = Instance.new("Part")
	Part.Name = Name
	Part.Anchored = true
	Part.Position = Vector3.new(X, 50, 0)
	Part.Parent = workspace
	return Part
end
local Home = New("DocsHome", 0)
Player.ReplicationFocus = Home
local Far, Farther = New("DocsFar", 5000), New("DocsFarther", -9000)
P.meet("made")
P.meet("looked")
Player:AddReplicationFocus(Far)
P.meet("added")
P.meet("looked-again")
Player:AddReplicationFocus(Farther)
P.meet("both")
P.meet("looked-at-both")
Player:RemoveReplicationFocus(Far)
P.meet("removed")
New("DocsAfter", 5010)
New("DocsNear", 10)
New("DocsNearFarther", -9010)
P.meet("made-after")
P.meet("done")
--- client
local LocalPlayer = game:GetService("Players").LocalPlayer
local function Here(Name)
	return workspace:FindFirstChild(Name) ~= nil
end
P.meet("made")
workspace:WaitForChild("DocsHome", 5)
task.wait(0.5)
print(`at-first {Here("DocsHome")} {Here("DocsFar")} {Here("DocsFarther")}`)
-- "It has no effect when called from a LocalScript"
pcall(LocalPlayer.AddReplicationFocus, LocalPlayer, workspace.DocsHome)
P.meet("looked")
P.meet("added")
workspace:WaitForChild("DocsFar", 5)
print(`added {Here("DocsHome")} {Here("DocsFar")} {Here("DocsFarther")}`)
P.meet("looked-again")
P.meet("both")
workspace:WaitForChild("DocsFarther", 5)
print(`both {Here("DocsHome")} {Here("DocsFar")} {Here("DocsFarther")}`)
P.meet("looked-at-both")
P.meet("removed")
P.meet("made-after")
workspace:WaitForChild("DocsNear", 5)
workspace:WaitForChild("DocsNearFarther", 5)
task.wait(0.5)
-- (what streamed in before may stay: "the engine is allowed to retain previously loaded content beyond the target radius")
print(`after-removed near {Here("DocsNear")} near-the-other {Here("DocsNearFarther")} near-the-removed {Here("DocsAfter")}`)
P.meet("done")
