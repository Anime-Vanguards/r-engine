-- parity: loopback
-- Player:ClearCharacterAppearance on characters a script painted over their BodyColors: each side on an R6 and an R15 rig of plain
-- parts of its own. The parts' Colors and what is left right after the call and two Heartbeats on, and whether the BodyColors it took
-- out can come in again. Then a client's own BodyColors writes in the two places where a client runs Luau while it takes what its
-- server sent: after Remote:InvokeServer returns, and in OnClientInvoke
-- members: Player:ClearCharacterAppearance, BodyColors.HeadColor3, BasePart.Color, Player.Character
local Run, Storage = game:GetService("RunService"), game:GetService("ReplicatedStorage")
local RED, GREEN, BLUE = Color3.fromRGB(230, 20, 20), Color3.fromRGB(20, 200, 20), Color3.fromRGB(20, 20, 230)
local KNOWN = { ["230,20,20"] = "red", ["20,200,20"] = "green", ["20,20,230"] = "blue" }
local RIGS = { R6 = { "Head", "Torso", "Left Arm" }, R15 = { "Head", "UpperTorso", "LeftHand" } }
local function Named(C)
	local Key = `{math.round(C.R * 255)},{math.round(C.G * 255)},{math.round(C.B * 255)}`
	return KNOWN[Key] or Key
end
local function See(Model)
	local List = {}
	for _, Child in Model:GetChildren() do
		if Child:IsA("BasePart") then
			table.insert(List, `{Child.Name} {Named(Child.Color)}`)
		else
			table.insert(List, Child.ClassName)
		end
	end
	return table.concat(List, ", ")
end
-- (a copy's children come in an order of the network's)
local function Limbs(Model)
	return `Head {Named(Model.Head.Color)}, Torso {Named(Model.Torso.Color)}, Left Arm {Named(Model["Left Arm"].Color)}`
end
local function Beats(Count)
	for _ = 1, Count do
		Run.Heartbeat:Wait()
	end
end
local function Rig(Name, Kind)
	local Model = Instance.new("Model")
	Model.Name = Name
	for _, Limb in RIGS[Kind] do
		local Part = Instance.new("Part")
		Part.Name, Part.Anchored, Part.Position, Part.Color = Limb, true, Vector3.new(0, 600, 0), BLUE
		Part.Parent = Model
	end
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RigType = (Enum.HumanoidRigType :: any)[Kind]
	Humanoid.Parent = Model
	Instance.new("Shirt").Parent = Model
	local Body = Instance.new("BodyColors")
	for _, Limb in { "Head", "Torso", "LeftArm", "RightArm", "LeftLeg", "RightLeg" } do
		(Body :: any)[Limb .. "Color3"] = RED
	end
	Body.Parent = Model
	Model.Parent = workspace
	return Model, Body
end
local function Clear(Player, Kind)
	local Model, Body = Rig("Cleared" .. P.side .. Kind, Kind)
	Player.Character = Model
	Beats(2)
	print(`{Kind} dressed: {See(Model)}`)
	local Torso = Model:FindFirstChild(if Kind == "R6" then "Torso" else "UpperTorso")
	Torso.Color = GREEN
	Beats(2)
	print(`{Kind} painted: {See(Model)}`)
	local Order = {}
	for _, Child in Model:GetChildren() do
		if Child:IsA("BasePart") then
			Child:GetPropertyChangedSignal("Color"):Connect(function()
				table.insert(Order, `{Child.Name} {Named(Child.Color)}`)
			end)
		end
	end
	Body.Destroying:Connect(function()
		table.insert(Order, "Destroying")
	end)
	Player:ClearCharacterAppearance()
	print(`{Kind} cleared: {See(Model)}`)
	Beats(2)
	print(`{Kind} later: {See(Model)}; events: {table.concat(Order, ", ")}`)
	print(`{Kind} body colors: parent {Body.Parent}, again {pcall(function()
		Body.Parent = Model
	end)}: {See(Model)}`)
	Player.Character = nil
	Beats(2)
	Model:Destroy()
end
--- server
game:GetService("Players").CharacterAutoLoads = false
local Remote = Instance.new("RemoteFunction")
Remote.Name = "Ask"
Remote.OnServerInvoke = function()
	return "answer"
end
Remote.Parent = Storage
local Sent = Rig("Sent", "R6")
Sent.Torso.Color = GREEN
local Player = P.player()
P.meet("begun")
for _, Kind in { "R6", "R15" } do
	Clear(Player, Kind)
end
P.meet("cleared")
P.meet("own")
print("callback answered", Remote:InvokeClient(Player))
P.meet("done")
print("sent stays:", Limbs(Sent))
--- client
local Player = P.player()
P.meet("begun")
P.meet("cleared")
for _, Kind in { "R6", "R15" } do
	Clear(Player, Kind)
end
local Remote = Storage:WaitForChild("Ask")
local Sent = workspace:WaitForChild("Sent")
local Body = Sent:WaitForChild("Body Colors")
for _, Limb in RIGS.R6 do
	Sent:WaitForChild(Limb)
end
print("sent:", Limbs(Sent))
Remote.OnClientInvoke = function()
	Body.HeadColor3 = RED
	print("in the callback:", Limbs(Sent))
	return "client"
end
print("invoked", Remote:InvokeServer())
Body.HeadColor3 = BLUE
print("after the answer:", Limbs(Sent))
Beats(2)
print("later:", Limbs(Sent))
P.meet("own")
P.meet("done")
print("at the end:", Limbs(Sent))
