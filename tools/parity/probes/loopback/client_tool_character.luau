-- parity: loopback place=studio
-- A tool in a model a client's script makes, which then becomes the player's character: whether it is equipped, and what
-- UnequipTools and EquipTool do with it after that
-- members: Player.Character, Tool.Equipped
local Players, Run = game:GetService("Players"), game:GetService("RunService")
if Run:IsServer() then P.meet("done") return end
local Player = Players.LocalPlayer
local Before = Player.Character or Player.CharacterAdded:Wait()
local Backpack = Player:WaitForChild("Backpack")
local function Frames(N) for _ = 1, N do Run.Heartbeat:Wait() end end
Frames(30)
local function Character()
	local Model = Instance.new("Model")
	Model.Name = "Made"
	Instance.new("Humanoid").Parent = Model
	local Root = Instance.new("Part")
	Root.Name, Root.Anchored, Root.Position = "HumanoidRootPart", true, Vector3.new(0, 300, 0)
	Root.Parent = Model
	return Model
end
local function Tool(Name, Log)
	local New = Instance.new("Tool")
	New.Name, New.RequiresHandle = Name, false
	New.Equipped:Connect(function(Mouse) table.insert(Log, "Equipped " .. Name .. " " .. typeof(Mouse)) end)
	New.Unequipped:Connect(function() table.insert(Log, "Unequipped " .. Name) end)
	return New
end
for _, How in { "tool, then character", "character, then tool", "tool, model in, then character", "character, then model in with tool", "tool in the Backpack, then EquipTool" } do
	local Log, Model = {}, Character()
	local E, C = Tool("E", Log), Tool("C", Log)
	C.Parent = Backpack
	local function Say(What)
		Frames(3)
		print(`{How} | {What} | E in {E.Parent}, C in {C.Parent} | {table.concat(Log, ", ")}`)
		table.clear(Log)
	end
	if How == "tool, then character" then
		Model.Parent = workspace
		E.Parent = Model
		Say("before it is the character")
		Player.Character = Model
	elseif How == "character, then tool" then
		Model.Parent = workspace
		Player.Character = Model
		E.Parent = Model
	elseif How == "tool, model in, then character" then
		E.Parent = Model
		Model.Parent = workspace
		Say("before it is the character")
		Player.Character = Model
	elseif How == "character, then model in with tool" then
		E.Parent = Model
		Player.Character = Model
		Model.Parent = workspace
	else
		Model.Parent = workspace
		Player.Character = Model
		E.Parent = Backpack
		Model.Humanoid:EquipTool(E)
	end
	Say("as the character")
	Model.Humanoid:EquipTool(C)
	Say("EquipTool C")
	Model.Humanoid:EquipTool(E)
	Say("EquipTool E")
	Model.Humanoid:UnequipTools()
	Say("UnequipTools")
	Player.Character = Before
	E:Destroy()
	C:Destroy()
	Model:Destroy()
	Frames(3)
end
P.meet("done")
