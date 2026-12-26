-- parity: loopback
-- A tool the server gives a model that is no character, as its client has it: Equipped, the grip and Activate, for a tool with a
-- Handle whose RequiresHandle is on or off, and one without. Made straight in the model, inside it as it comes, or moved in from
-- ReplicatedStorage and the Workspace.
-- members: Tool.Equipped, Tool.RequiresHandle, Tool:Activate, Tool.Activated
local Run = game:GetService("RunService")
local Storage = game:GetService("ReplicatedStorage")
local KINDS = { { "a handle, required", true, true }, { "a handle, not required", false, true }, { "no handle, not required", false, false } }
local WAYS = { "made in it", "inside it", "from ReplicatedStorage", "from the Workspace" }
local function Frames(N) for _ = 1, N do Run.Heartbeat:Wait() end end
local Log = {}
local function Hear(Tool)
	Tool.Equipped:Connect(function() table.insert(Log, "Equipped") end)
	Tool.Unequipped:Connect(function() table.insert(Log, "Unequipped") end)
	Tool.Activated:Connect(function() table.insert(Log, "Activated") end)
end
local function Heard()
	local Text = if #Log == 0 then "nothing" else table.concat(Log, ", ")
	table.clear(Log)
	return Text
end
local function See(Label, Model)
	local Tool = Model and Model:FindFirstChildOfClass("Tool")
	local Grip = Model and Model:FindFirstChild("RightHand") and Model.RightHand:FindFirstChild("RightGrip")
	print(`{Label} | tool {Tool ~= nil} | {Heard()} | {if Grip then `{Grip.ClassName} {Grip.Part1}` else "no grip"}`)
	return Tool
end
--- server
P.player()
P.meet("start")
for _, Kind in KINDS do
	for _, Way in WAYS do
		local Model = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
		Model.Name = "Npc"
		Model.HumanoidRootPart.Anchored = true
		Model:PivotTo(CFrame.new(0, 60, -20))
		local Tool = Instance.new("Tool")
		Tool.Name, Tool.RequiresHandle = "Sword", Kind[2]
		if Kind[3] then
			local Handle = Instance.new("Part")
			Handle.Name, Handle.Size, Handle.CanCollide, Handle.Anchored = "Handle", Vector3.new(0.3, 3, 0.3), false, true
			Handle.Parent = Tool
		end
		Hear(Tool)
		if Way == "inside it" then
			Tool.Parent = Model
			Model.Parent = workspace
		else
			Model.Parent = workspace
			if Way ~= "made in it" then
				Tool.Parent = if Way == "from the Workspace" then workspace else Storage
			end
			Frames(20)
			Tool.Parent = Model
		end
		local Label = `{Kind[1]}, {Way}`
		P.meet(Label)
		Frames(20)
		See(Label, Model)
		-- (the client activates its copy between the two)
		P.meet(`{Label} seen`)
		P.meet(`{Label} activated`)
		Tool:Destroy()
		Model:Destroy()
		P.meet(`{Label} gone`)
		-- (the next one is made once the client has heard the last of this one)
		Frames(60)
		table.clear(Log)
	end
end
--- client
game.DescendantAdded:Connect(function(X)
	if X:IsA("Tool") and X.Name == "Sword" then Hear(X) end
end)
P.meet("start")
for _, Kind in KINDS do
	for _, Way in WAYS do
		local Label = `{Kind[1]}, {Way}`
		P.meet(Label)
		Frames(20)
		local Tool = See(Label, workspace:FindFirstChild("Npc"))
		if Tool then
			Tool:Activate()
			Frames(2)
			print(`{Label}, activated | {Heard()}`)
		end
		P.meet(`{Label} seen`)
		P.meet(`{Label} activated`)
		P.meet(`{Label} gone`)
		Frames(10)
		table.clear(Log)
	end
end
