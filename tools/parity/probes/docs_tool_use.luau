-- A Tool in use as Roblox's reference states it (expected/docs_tool_use.txt names the pages), on a character the client made:
-- Equipped firing with the player's Mouse when the tool is equipped and Unequipped when it is put away, neither "when
-- Tool.RequiresHandle is enabled and no handle is present", both without a handle when RequiresHandle is off; Activate and
-- Deactivate firing their events while the tool is equipped, not while Enabled is false, and for a ManualActivationOnly tool too
-- members: Tool.Equipped, Tool.Unequipped, Tool.Activated, Tool.Deactivated, Tool.Enabled, Tool.ManualActivationOnly
-- members: Tool.RequiresHandle
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
-- a character of the local player's, made here: a Humanoid, a HumanoidRootPart, a Head, a Torso and a right arm
local Player = game:GetService("Players").LocalPlayer
if not Player then
	print("no local player")
	return
end
local function Rig()
	local Model = Instance.new("Model")
	Model.Name = "DocsRig"
	local Joined = {}
	for Name, Place in { HumanoidRootPart = Vector3.new(0, 500, 0), Torso = Vector3.new(0, 500, 0), Head = Vector3.new(0, 501.5, 0), ["Right Arm"] = Vector3.new(1.5, 500, 0) } do
		local Part = Instance.new("Part")
		Part.Name = Name
		Part.Size = if Name == "Head" or Name == "Right Arm" then Vector3.one else Vector3.new(2, 2, 1)
		Part.Position = Place
		Part.Anchored = true
		Part.Parent = Model
		Joined[Name] = Part
	end
	Model.PrimaryPart = Joined.HumanoidRootPart
	local Humanoid = Instance.new("Humanoid")
	Humanoid.Parent = Model
	local Shoulder = Instance.new("Motor6D")
	Shoulder.Name = "Right Shoulder"
	Shoulder.Part0, Shoulder.Part1 = Joined.Torso, Joined["Right Arm"]
	Shoulder.C0 = CFrame.new(1.5, 0, 0)
	Shoulder.Parent = Joined.Torso
	Model.Parent = workspace
	return Model, Humanoid, Joined
end
local Model, Humanoid = Rig()
Player.Character = Model
local Backpack = Player:FindFirstChildOfClass("Backpack") or Instance.new("Backpack", Player)

local function Made(Handle)
	local Tool = Instance.new("Tool")
	if Handle then
		local Part = Instance.new("Part")
		Part.Name = "Handle"
		Part.Parent = Tool
	end
	local Seen = { Equipped = 0, Unequipped = 0, Activated = 0, Deactivated = 0 }
	Tool.Equipped:Connect(function(Mouse)
		Seen.Equipped += 1
		Seen.Mouse = typeof(Mouse) == "Instance" and Mouse:IsA("Mouse")
	end)
	for _, Name in { "Unequipped", "Activated", "Deactivated" } do
		Tool[Name]:Connect(function()
			Seen[Name] += 1
		end)
	end
	Tool.Parent = Backpack
	return Tool, Seen
end
local function Settle()
	task.wait()
	task.wait()
end

local Tool, Seen = Made(true)
Show("equipped", function()
	Humanoid:EquipTool(Tool)
	Settle()
	return `{Seen.Equipped} mouse {Seen.Mouse} unequipped {Seen.Unequipped}`
end)
Show("activate", function()
	Tool:Activate()
	Settle()
	return `{Seen.Activated} {Seen.Deactivated}`
end)
Show("deactivate", function()
	Tool:Deactivate()
	Settle()
	return `{Seen.Activated} {Seen.Deactivated}`
end)
-- "When set to false, the tool is disabled ...; this prevents the tool from being activated or deactivated by the
-- Tool:Activate() and Tool:Deactivate() methods, and it prevents the Tool.Activated and Tool.Deactivated events from firing"
Show("disabled", function()
	Tool.Enabled = false
	Tool:Activate()
	Settle()
	Tool:Deactivate()
	Settle()
	return `{Seen.Activated} {Seen.Deactivated}`
end)
Show("enabled-again", function()
	Tool.Enabled = true
	Tool:Activate()
	Settle()
	Tool:Deactivate()
	Settle()
	return `{Seen.Activated} {Seen.Deactivated}`
end)
-- "When set to true, the tool will only fire Tool.Activated when Tool:Activate() is called"
Show("manual-only", function()
	Tool.ManualActivationOnly = true
	Tool:Activate()
	Settle()
	Tool:Deactivate()
	Settle()
	return `{Seen.Activated} {Seen.Deactivated}`
end)
Show("unequipped", function()
	Humanoid:UnequipTools()
	Settle()
	return `{Seen.Equipped} {Seen.Unequipped} in the backpack {Tool.Parent == Backpack}`
end)

-- "this event does not fire when Tool.RequiresHandle is enabled and no handle is present"
local Bare, BareSeen = Made(false)
Show("handle-required", function()
	Humanoid:EquipTool(Bare)
	Settle()
	Humanoid:UnequipTools()
	Settle()
	return `{Bare.RequiresHandle} {BareSeen.Equipped} {BareSeen.Unequipped}`
end)
-- "When set to false, the tool will function even without a handle"
local Free, FreeSeen = Made(false)
Show("handle-not-required", function()
	Free.RequiresHandle = false
	Humanoid:EquipTool(Free)
	Settle()
	Free:Activate()
	Settle()
	Humanoid:UnequipTools()
	Settle()
	return `{FreeSeen.Equipped} {FreeSeen.Activated} {FreeSeen.Unequipped}`
end)
Player.Character = nil
Model:Destroy()
