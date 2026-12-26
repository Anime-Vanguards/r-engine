-- When a WeldConstraint that Model:MoveTo switched off holds again: at which event of which frame, by the event the move was made in, by
-- what can collide, by how many models moved in that frame, and with other moves before it does.
P.sync()
workspace.Gravity = 0
local RunService = game:GetService("RunService")
local Step = Vector3.new(0, 0, 4)
local Row = 0
local function Block(Size, At, Parent, Free, Through)
	local Part = Instance.new("Part")
	Part.Size, Part.Position, Part.Anchored, Part.CanCollide = Vector3.one * Size, At, not Free, not Through
	Part.Parent = Parent
	return Part
end
local function Make(Spec)
	Row += 1
	local At = Vector3.new((Row % 40) * 40, 100, (Row // 40) * 60)
	local Folder, M = Instance.new("Folder"), Instance.new("Model")
	local Outer = Block(2, At, Folder, Spec.Free, Spec.Through)
	local Held = Block(2, At + Vector3.zAxis * 6, M, Spec.Free, Spec.Through)
	Block(2, At + Vector3.zAxis * 12, M, Spec.Free, Spec.Through)
	local Joint = Instance.new("WeldConstraint")
	Joint.Part0, Joint.Part1 = Outer, Held
	Joint.Parent = Folder
	M.Parent, Folder.Parent = Folder, workspace
	return { Folder = Folder, Model = M, Outer = Outer, Held = Held, Joint = Joint }
end
local Events = {
	{ "PreAnimation", RunService.PreAnimation },
	{ "PreSimulation", RunService.PreSimulation },
	{ "PostSimulation", RunService.PostSimulation },
	{ "Heartbeat", RunService.Heartbeat },
}
if RunService:IsClient() then
	table.insert(Events, 1, { "PreRender", RunService.PreRender })
end
-- moves in the event named From, then looks at every event: { event after event, "on" or "off" }
local function When(Label, Spec, From, Move, Count)
	local Cases = {}
	for Index = 1, Count or 1 do
		Cases[Index] = Make(Spec)
	end
	for _ = 1, 4 do
		task.wait()
	end
	local Told = {}
	local Case = Cases[1]
	Case.Joint:GetPropertyChangedSignal("Enabled"):Connect(function()
		table.insert(Told, `told {tostring(Case.Joint.Enabled)}`)
	end)
	local Links = {}
	local Moved, Seen, Last = false, 0, nil
	local Frames = 0
	for _, Event in Events do
		table.insert(Links, Event[2]:Connect(function()
			if not Moved then
				if Event[1] == From then
					Moved = true
					for _, Each in Cases do
						Move(Each)
					end
					Last = Case.Joint.Enabled
					table.insert(Told, `at once {tostring(Last)}`)
				end
				return
			end
			Seen += 1
			if Event[1] == From then
				Frames += 1
			end
			if Case.Joint.Enabled ~= Last then
				Last = Case.Joint.Enabled
				table.insert(Told, `{tostring(Last)} at {Event[1]} {Frames}`)
			end
		end))
	end
	repeat
		task.wait()
	until Frames >= 8
	for _, Link in Links do
		Link:Disconnect()
	end
	print(Label, "|", From, "|", table.concat(Told, ", "))
	for _, Each in Cases do
		Each.Folder:Destroy()
	end
end
local function MoveTo(Case)
	Case.Model:MoveTo(Case.Model:GetPivot().Position + Step)
end
for Turn = 1, 2 do
	for _, Event in Events do
		When(`alone {Turn}`, {}, Event[1], MoveTo)
	end
end
When("can't collide", { Through = true }, "Heartbeat", MoveTo)
When("free", { Free = true }, "Heartbeat", MoveTo)
When("free, can't collide", { Free = true, Through = true }, "Heartbeat", MoveTo)
When("ten", {}, "Heartbeat", MoveTo, 10)
When("two hundred", {}, "Heartbeat", MoveTo, 200)
When("two hundred that can't collide", { Through = true }, "Heartbeat", MoveTo, 200)
When("twice", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	MoveTo(Case)
end)
When("then PivotTo", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Model:PivotTo(Case.Model:GetPivot() + Step)
end)
When("then the held part's Position", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Held.Position += Step
end)
When("then the held part's CFrame", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Held.CFrame += Step
end)
When("then the outer part's Position", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Outer.Position -= Step
end)
When("then switched on", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Joint.Enabled = true
end)
When("then switched off", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Joint.Enabled = false
end)
When("then switched on and off", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Joint.Enabled = true
	Case.Joint.Enabled = false
end)
When("then out of the world and back", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Folder.Parent = nil
	Case.Folder.Parent = workspace
end)
When("then the model out of the world and back", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Model.Parent = nil
	Case.Model.Parent = workspace
end)
When("then another Part1", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Joint.Part1 = Case.Model:GetChildren()[2]
end)
When("then move", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Model:move(Case.Model:GetPivot().Position + Step)
end)
When("then MakeJoints", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Model:MakeJoints()
end)
When("then the held part's MakeJoints", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Held:MakeJoints()
end)
When("then BreakJoints", {}, "Heartbeat", function(Case)
	MoveTo(Case)
	Case.Model:BreakJoints()
end)
