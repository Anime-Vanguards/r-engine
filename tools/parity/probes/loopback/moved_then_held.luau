-- parity: loopback physics=on seconds=120
-- parity-page: networking group="Replication"
-- Where a loose body of the player's is on both sides that the server moves (PivotTo, 10 studs along Z) in PreAnimation, or once more in
-- PostSimulation, and holds in that frame's Heartbeat: their character or a part a script gave them, by its own Anchored, by a weld to an
-- anchored part, or by one in a Camera, which the client doesn't get. How far each copy has moved half a second on, and half a second after
-- it is let go. All but the Camera again with SetNetworkOwner(nil) on another part, which is the player's until then, between the two moves
-- or just before the hold, and, as a control, for a body that is never held. And where a part is that slides along X 400 studs from the
-- player, theirs by a script, and that the server moves, anchors and loosens in one Heartbeat, with that call after the move or without it,
-- or only moves.
-- members: PVInstance:PivotTo
local CASES = {}
for _, Body in { "character", "part" } do
	for _, Way in { "Anchored", "Weld", "Camera" } do
		for _, Times in { 1, 2 } do
			table.insert(CASES, { Body = Body, Way = Way, Times = Times })
		end
	end
end
for _, Body in { "character", "part" } do
	for _, Times in { 1, 2 } do
		table.insert(CASES, { Body = Body, Way = "never held", Times = Times })
	end
	for _, Way in { "Anchored", "Weld", "never held" } do
		for _, Call in { "a call between the moves", "a call before the hold" } do
			table.insert(CASES, { Body = Body, Way = Way, Times = 2, Call = Call })
		end
	end
end
for _, Way in { "never held", "Anchored and loosened at once" } do
	for _, Call in { false, "a call before the hold" } do
		table.insert(CASES, { Body = "sliding part", Way = Way, Times = 1, Call = Call or nil })
	end
end
local function Name(Case)
	return `{Case.Body}, moved {Case.Times} times, {Case.Way}{if Case.Call then `, {Case.Call}` else ""}`
end
--- server
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local Heartbeat = RunService.Heartbeat
local V = Vector3.new
Players.CharacterAutoLoads = false
local Player = P.player()
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
local Floor, Spawn = Instance.new("Part"), Instance.new("SpawnLocation")
Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(1200, 1, 1200), V(0, -0.5, 0), workspace
Spawn.Anchored, Spawn.CanCollide, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, V(4, 1, 4), V(0, -0.5, 0), workspace
P.meet("ready")
Player:LoadCharacter()
Hold(1.5)
local Character = Player.Character
local Root = Character:WaitForChild("HumanoidRootPart")
local Loose, Slider, Other = Instance.new("Part"), Instance.new("Part"), Instance.new("Part")
Loose.Name, Loose.Size, Loose.Position, Loose.Parent = "Loose", V(2, 2, 2), V(14, 1, 0), workspace
Slider.Name, Slider.Size, Slider.Position, Slider.CustomPhysicalProperties, Slider.Parent = "Slider", V(2, 2, 2), V(400, 1, 0), PhysicalProperties.new(1, 0, 0, 100, 1), workspace
Other.Size, Other.Position, Other.Parent = V(1, 1, 1), V(-14, 0.5, 0), workspace
Loose:SetNetworkOwner(Player)
Hold(0.5)
for Number, Case in CASES do
	local Body, Way = Case.Body, Case.Way
	local Part = if Body == "part" then Loose elseif Body == "sliding part" then Slider else Root
	local Model = if Body == "character" then Character else Part
	local Box, Post, Weld = Instance.new(if Way == "Camera" then "Camera" else "Folder"), Instance.new("Part"), Instance.new("Weld")
	Post.Size, Post.CanCollide, Post.Anchored, Post.Position, Post.Parent, Box.Parent = V(1, 1, 1), false, true, V(0, 40, 0), Box, workspace
	Model:PivotTo(CFrame.new(if Body == "part" then V(14, 1, 0) elseif Body == "sliding part" then V(400, 1, 0) else V(0, Model:GetPivot().Y, 0)))
	Other:SetNetworkOwner(Player)
	if Body == "sliding part" then
		-- (pushed while the server has it: the player goes on with it as it slides)
		Slider:SetNetworkOwner(nil)
		Slider.AssemblyLinearVelocity = V(20, 0, 0)
		Hold(0.2)
		Slider:SetNetworkOwner(Player)
	end
	Hold(0.5)
	local From = Part.Position.Z
	P.meet(`from {Number}`)
	P.meet(`read {Number}`)
	local Said = ""
	if Body == "sliding part" then
		local Owner, X = Part:GetNetworkOwner() == Player, Part.Position.X
		Hold(0.1)
		Said = `; before {if Owner then "the player's" else "the server's"}, {if Part.Position.X - X > 0.5 then "sliding" else "at rest"}`
		Heartbeat:Wait()
		Part.CFrame += V(0, 0, 10)
		if Case.Call then Other:SetNetworkOwner(nil) end
		if Way ~= "never held" then
			Part.Anchored = true
			Part.Anchored = false
		end
	else
		RunService.PreAnimation:Wait()
		Model:PivotTo(Model:GetPivot() + V(0, 0, 10))
		if Case.Call == "a call between the moves" then Other:SetNetworkOwner(nil) end
		RunService.PostSimulation:Wait()
		if Case.Times == 2 then Model:PivotTo(Model:GetPivot() + V(0, 0, 10)) end
		Heartbeat:Wait()
		if Case.Call == "a call before the hold" then Other:SetNetworkOwner(nil) end
		if Way == "Anchored" then
			Part.Anchored = true
		elseif Way ~= "never held" then
			Weld.C0, Weld.Part0, Weld.Part1, Weld.Parent = Post.CFrame:ToObjectSpace(Part.CFrame), Post, Part, Box
		end
	end
	Hold(0.5)
	local Held = math.round(Part.Position.Z - From)
	P.meet(`held {Number}`)
	P.meet(`seen {Number}`)
	if Way == "Anchored" then Part.Anchored = false else Weld:Destroy() end
	Hold(0.5)
	print(`{Name(Case)}: held {Held}, loose {math.round(Part.Position.Z - From)}{Said}`)
	P.meet(`loose {Number}`)
	P.meet(`done {Number}`)
	Box:Destroy()
	if Body == "part" then Loose:SetNetworkOwner(Player) end
end
P.meet("end")
--- client
local Player = P.player()
P.meet("ready")
for Number, Case in CASES do
	P.meet(`from {Number}`)
	local Part = if Case.Body == "part" then workspace:WaitForChild("Loose") elseif Case.Body == "sliding part" then workspace:WaitForChild("Slider") else Player.Character:WaitForChild("HumanoidRootPart")
	local From = Part.Position.Z
	P.meet(`read {Number}`)
	P.meet(`held {Number}`)
	local Held = math.round(Part.Position.Z - From)
	P.meet(`seen {Number}`)
	P.meet(`loose {Number}`)
	print(`{Name(Case)}: held {Held}, loose {math.round(Part.Position.Z - From)}`)
	P.meet(`done {Number}`)
end
P.meet("end")
