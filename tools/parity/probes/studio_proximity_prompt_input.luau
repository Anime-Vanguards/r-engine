-- Which signals ProximityPrompt:InputHoldBegin and InputHoldEnd fire, and in what order, on the prompt and on
-- ProximityPromptService, for a prompt with no hold and one with a 0.1 s hold (the reference says only that they
-- "signal" a press and its end) (no expected file: Studio records it; the player passed is shown only as whether it is
-- the client's own)
-- members: ProximityPrompt:InputHoldBegin, ProximityPrompt:InputHoldEnd, ProximityPrompt.Triggered
-- members: ProximityPrompt.TriggerEnded, ProximityPrompt.PromptButtonHoldBegan, ProximityPrompt.PromptButtonHoldEnded
-- members: ProximityPromptService.PromptTriggered, ProximityPromptService.PromptTriggerEnded
-- members: ProximityPromptService.PromptButtonHoldBegan, ProximityPromptService.PromptButtonHoldEnded
local Player = game:GetService("Players").LocalPlayer
local Service = game:GetService("ProximityPromptService")
local Log = {}
local function Who(Value)
	return if Value == nil then "nil" elseif Value == Player then "own" else typeof(Value)
end
local Part = Instance.new("Part")
Part.Anchored = true
Part.Parent = workspace
local function Run(Label, Hold)
	table.clear(Log)
	local Prompt = Instance.new("ProximityPrompt")
	Prompt.HoldDuration = Hold
	Prompt.Parent = Part
	local Connections = {}
	for _, Name in { "Triggered", "TriggerEnded", "PromptButtonHoldBegan", "PromptButtonHoldEnded" } do
		table.insert(Connections, (Prompt :: any)[Name]:Connect(function(Value)
			table.insert(Log, "prompt." .. Name .. ":" .. Who(Value))
		end))
	end
	for _, Name in { "PromptTriggered", "PromptTriggerEnded", "PromptButtonHoldBegan", "PromptButtonHoldEnded" } do
		table.insert(Connections, (Service :: any)[Name]:Connect(function(Which, Value)
			table.insert(Log, "service." .. Name .. ":" .. tostring(Which == Prompt) .. ":" .. Who(Value))
		end))
	end
	print(Label .. " begin " .. P.try(function()
		Prompt:InputHoldBegin()
	end))
	-- 0.25 s: past the 0.1 s hold on any frame boundary
	task.wait(0.25)
	print(Label .. " end " .. P.try(function()
		Prompt:InputHoldEnd()
	end))
	task.wait()
	task.wait()
	print(Label .. " events " .. (if #Log == 0 then "none" else table.concat(Log, " ")))
	for _, Connection in Connections do
		Connection:Disconnect()
	end
	Prompt:Destroy()
end
P.sync()
Run("no-hold", 0)
Run("hold", 0.1)
Part:Destroy()
