-- Which prompts a client shows, as Roblox's reference states it (expected/docs_prompt_shown.txt names the pages): a prompt within
-- MaxActivationDistance of the character, Enabled, with the service Enabled and, where it RequiresLineOfSight, "a clear path from
-- the camera to the object"; its Exclusivity beside another prompt; no more than MaxPromptsVisible; and an indicator "farther than
-- MaxActivationDistance but no farther than MaxIndicatorDistance". Each line lists what PromptShown and PromptHidden, and the
-- service's same events, left shown.
-- members: ProximityPrompt.Enabled, ProximityPrompt.Exclusivity, ProximityPrompt.MaxActivationDistance
-- members: ProximityPrompt.RequiresLineOfSight, ProximityPrompt.PromptShown, ProximityPrompt.PromptHidden
-- members: ProximityPrompt.IndicatorShown, ProximityPrompt.IndicatorHidden, ProximityPromptService.Enabled
-- members: ProximityPromptService.MaxPromptsVisible, ProximityPromptService.PromptShown, ProximityPromptService.PromptHidden
-- members: ProximityPromptService.IndicatorShown, ProximityPromptService.IndicatorHidden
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
local Service = game:GetService("ProximityPromptService")
local Character = Rig()
Player.Character = Character
local Centre = Vector3.new(0, 500, 0)
local Camera = workspace.CurrentCamera
Camera.CameraType = Enum.CameraType.Scriptable
Camera.CFrame = CFrame.new(Centre + Vector3.new(0, 4, 12), Centre)

-- what is shown now, by each prompt's events and by the service's
local Own, Served = {}, {}
for _, Kind in { "Prompt", "Indicator" } do
	Service[Kind .. "Shown"]:Connect(function(Prompt)
		Served[Kind .. " " .. Prompt.Name] = true
	end)
	Service[Kind .. "Hidden"]:Connect(function(Prompt)
		Served[Kind .. " " .. Prompt.Name] = nil
	end)
end
local function Make(Name, X, Set)
	local Part = Instance.new("Part")
	Part.Anchored = true
	Part.Size = Vector3.one
	Part.Position = Centre + Vector3.new(X, 0, 3)
	local Prompt = Instance.new("ProximityPrompt")
	Prompt.Name = Name
	Prompt.MaxActivationDistance = 10
	Prompt.RequiresLineOfSight = false
	for Key, Value in Set or {} do
		Prompt[Key] = Value
	end
	for _, Kind in { "Prompt", "Indicator" } do
		Prompt[Kind .. "Shown"]:Connect(function()
			Own[Kind .. " " .. Name] = true
		end)
		Prompt[Kind .. "Hidden"]:Connect(function()
			Own[Kind .. " " .. Name] = nil
		end)
	end
	Prompt.Parent = Part
	Part.Parent = workspace
	return Prompt, Part
end
local function List(Set)
	local Names = {}
	for Name in Set do
		table.insert(Names, Name)
	end
	table.sort(Names)
	return if #Names == 0 then "none" else table.concat(Names, ", ")
end
local function Now()
	task.wait(0.4)
	local Mine, Theirs = List(Own), List(Served)
	return if Mine == Theirs then Mine else `its own {Mine}; the service's {Theirs}`
end
local function Clean(...)
	for _, Part in { ... } do
		Part:Destroy()
	end
	task.wait(0.4)
	table.clear(Own)
	table.clear(Served)
end

local Prompt, Part = Make("A", 4)
Show("in-range", Now)
Show("moved-away", function()
	Part.Position = Centre + Vector3.new(30, 0, 0)
	return Now()
end)
Show("max-activation-distance", function()
	Prompt.MaxActivationDistance = 40
	return Now()
end)
Show("disabled", function()
	Prompt.Enabled = false
	local Off = Now()
	Prompt.Enabled = true
	return `{Off}, enabled {Now()}`
end)
Show("service-disabled", function()
	Service.Enabled = false
	local Off = Now()
	Service.Enabled = true
	return `{Off}, enabled {Now()}`
end)
Show("indicator", function()
	Prompt.MaxActivationDistance = 10
	Prompt.MaxIndicatorDistance = 35
	local Far = Now()
	Part.Position = Centre + Vector3.new(5, 0, 0)
	local Near = Now()
	Part.Position = Centre + Vector3.new(60, 0, 0)
	return `farther {Far}, near {Near}, too far {Now()}`
end)
Show("indicator-off", function()
	Prompt.MaxIndicatorDistance = 0
	Part.Position = Centre + Vector3.new(30, 0, 0)
	return Now()
end)
Clean(Part)

Show("line-of-sight", function()
	local Sight, Seen = Make("Seen", 4, { RequiresLineOfSight = true })
	local Open = Now()
	local Wall = Instance.new("Part")
	Wall.Anchored = true
	Wall.Size = Vector3.new(40, 40, 1)
	Wall.Position = Centre + Vector3.new(0, 0, 7)
	Wall.Parent = workspace
	local Blocked = Now()
	Sight.RequiresLineOfSight = false
	local Ignored = Now()
	Clean(Seen, Wall)
	return `clear {Open}, blocked {Blocked}, not required {Ignored}`
end)
local function Pair(Exclusivity, KeyA, KeyB)
	local _, PartA = Make("A", 4, { Exclusivity = Exclusivity, KeyboardKeyCode = KeyA })
	local _, PartB = Make("B", 5, { Exclusivity = Exclusivity, KeyboardKeyCode = KeyB })
	task.wait(0.4)
	local Count = 0
	for _ in Own do
		Count += 1
	end
	Clean(PartA, PartB)
	return Count
end
Show("one-per-button", function()
	local Kind = Enum.ProximityPromptExclusivity.OnePerButton
	return `same key {Pair(Kind, Enum.KeyCode.E, Enum.KeyCode.E)} shown, two keys {Pair(Kind, Enum.KeyCode.E, Enum.KeyCode.F)} shown`
end)
Show("one-globally", function()
	return `two keys {Pair(Enum.ProximityPromptExclusivity.OneGlobally, Enum.KeyCode.E, Enum.KeyCode.F)} shown`
end)
Show("always-show", function()
	return `same key {Pair(Enum.ProximityPromptExclusivity.AlwaysShow, Enum.KeyCode.E, Enum.KeyCode.E)} shown`
end)
Show("max-prompts-visible", function()
	Service.MaxPromptsVisible = 1
	local One = Pair(Enum.ProximityPromptExclusivity.AlwaysShow, Enum.KeyCode.E, Enum.KeyCode.F)
	Service.MaxPromptsVisible = 16
	return `{One} of 2 shown`
end)
