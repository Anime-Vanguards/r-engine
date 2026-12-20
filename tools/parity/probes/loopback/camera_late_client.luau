-- parity: loopback clients=2
-- parity-page: networking group="Replication"
-- A Camera a server script makes while one client is in the game and the other has yet to join: what each of them has of it and of
-- what is in it, beside a Folder made with it, and of a Part taken out of it once both are there.
local Players = game:GetService("Players")
local Storage = game:GetService("ReplicatedStorage")
local function Tree(Root)
	if not Root then
		return "nil"
	end
	local Parts = {}
	for _, Child in Root:GetChildren() do
		table.insert(Parts, Tree(Child))
	end
	table.sort(Parts)
	return `{Root.Name}:{Root.ClassName}` .. (if #Parts > 0 then "{" .. table.concat(Parts, ",") .. "}" else "")
end
local function Show(When)
	for _, Parent in { workspace, Storage } do
		print(`{When} {Parent.Name}: {Tree(Parent:FindFirstChild("Between"))}`)
	end
end
--- server
local Inner
for Index, Parent in { workspace, Storage } do
	if Index == 1 then
		P.player()
		print(`players as the Cameras are made: {#Players:GetPlayers()}`)
	end
	local Folder = Instance.new("Folder")
	Folder.Name = "Between"
	Folder.Parent = Parent
	local Camera = Instance.new("Camera")
	Camera.Name = "Cam"
	Camera.Parent = Folder
	local Part = Instance.new("Part")
	Part.Name = "Inner"
	Part.Anchored = true
	Part.Parent = Camera
	Instance.new("Folder", Part)
	Inner = Inner or Part
end
P.players()
P.meet("both")
Show("both in")
P.meet("both seen")
Inner.Parent = workspace.Between
P.meet("out")
Show("Inner out")
P.meet("out seen")
--- client
P.players()
P.meet("both")
task.wait(0.5)
Show("both in")
P.meet("both seen")
P.meet("out")
task.wait(0.5)
Show("Inner out")
P.meet("out seen")
