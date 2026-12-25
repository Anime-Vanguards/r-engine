-- Pressing a ProximityPrompt from a script as Roblox's reference states it (expected/docs_proximity_prompt_hold.txt names the
-- pages), next to a character the client made: without a HoldDuration InputHoldBegin triggers at once and no hold event fires;
-- with one the hold's events fire, Triggered only after it, and not when the press ends before; TriggerEnded once the button is let
-- go after a trigger; each event with the player, the service's with the prompt and the player
-- members: ProximityPrompt:InputHoldBegin, ProximityPrompt:InputHoldEnd, ProximityPrompt.HoldDuration
-- members: ProximityPrompt.Triggered, ProximityPrompt.TriggerEnded, ProximityPrompt.PromptButtonHoldBegan
-- members: ProximityPrompt.PromptButtonHoldEnded, ProximityPromptService.PromptTriggered
-- members: ProximityPromptService.PromptTriggerEnded, ProximityPromptService.PromptButtonHoldBegan
-- members: ProximityPromptService.PromptButtonHoldEnded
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
local Model = Rig()
Player.Character = Model
workspace.CurrentCamera.CFrame = CFrame.lookAt(Vector3.new(0, 503, 10), Vector3.new(0, 500, 0))
local Holder = Instance.new("Part")
Holder.Anchored = true
Holder.Size = Vector3.one
Holder.Position = Vector3.new(0, 500, -3)
Holder.Parent = workspace
local Prompt = Instance.new("ProximityPrompt")
Prompt.RequiresLineOfSight = false
Prompt.Parent = Holder

local Seen, Right = {}, true
for _, Name in { "PromptButtonHoldBegan", "PromptButtonHoldEnded", "Triggered", "TriggerEnded" } do
	Prompt[Name]:Connect(function(Who)
		table.insert(Seen, Name)
		Right = Right and Who == Player
	end)
end
local Service = game:GetService("ProximityPromptService")
local ServiceSeen = {}
for _, Name in { "PromptButtonHoldBegan", "PromptButtonHoldEnded", "PromptTriggered", "PromptTriggerEnded" } do
	Service[Name]:Connect(function(Given, Who)
		if Given == Prompt then
			table.insert(ServiceSeen, Name)
			Right = Right and Who == Player
		end
	end)
end
-- (the names of what fired, in alphabetical order: the pages do not state one event's place against another's)
local function Took()
	table.sort(Seen)
	table.sort(ServiceSeen)
	local Line = (if #Seen == 0 then "none" else table.concat(Seen, " ")) .. " / " .. (if #ServiceSeen == 0 then "none" else table.concat(ServiceSeen, " "))
	table.clear(Seen)
	table.clear(ServiceSeen)
	return Line
end
task.wait(0.5)

-- (triggered when the prompt's key or button is pressed)
Show("press", function()
	Prompt.HoldDuration = 0
	Prompt:InputHoldBegin()
	task.wait(0.1)
	return Took()
end)
-- (triggered when the prompt's key or button is released)
Show("release", function()
	Prompt:InputHoldEnd()
	task.wait(0.1)
	return Took()
end)
-- "or after a specified amount of time holding the button, if ProximityPrompt.HoldDuration is used"
Show("hold-before", function()
	Prompt.HoldDuration = 0.5
	Prompt:InputHoldBegin()
	task.wait(0.2)
	return Took()
end)
Show("hold-after", function()
	task.wait(0.6)
	local Line = Took()
	return if string.find(Line, "Triggered", 1, true) then "triggered" else Line
end)
Show("hold-release", function()
	Prompt:InputHoldEnd()
	task.wait(0.1)
	local Line = Took()
	return if string.find(Line, "TriggerEnded", 1, true) then "trigger ended" else Line
end)
-- "when the player ends holding down the button on a prompt with a non-zero HoldDuration"
Show("hold-short", function()
	Prompt:InputHoldBegin()
	task.wait(0.1)
	Prompt:InputHoldEnd()
	task.wait(0.6)
	return Took()
end)
Show("players-given", function()
	return Right
end)
