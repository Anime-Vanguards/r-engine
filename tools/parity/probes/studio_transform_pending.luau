-- A joint's Transform a script writes takes hold in the next simulation step: until then whatever places the parts again (C0, C1, Enabled,
-- a moved base, a joint or a rig put elsewhere and back, PivotTo) uses the Transform the last step applied, for a Motor6D and an
-- AnimationConstraint alike, and so does ResetPropertyToDefault. The step passes over a joint outside the Workspace and a disabled one:
-- with another Transform written there, it places its parts by the old one when it is back, at rest if none was applied, until its next
-- step. An AnimationConstraint's clone keeps the Transform and stands at rest (a Motor6D's loses it). Each line is where the arm is
-- beside its base, read at once, and after the next step ("then").
-- parity: physics=on
-- members: AnimationConstraint.Transform, JointInstance.C0, JointInstance.Enabled
local RunService = game:GetService("RunService")
local X, Y = CFrame.new(5, 0, 0), CFrame.new(0, 3, 0)
local Count = 0
local function Part(Model, Name, Anchored)
	local New = Instance.new("Part")
	New.Name, New.CanCollide, New.Anchored, New.CFrame, New.Parent = Name, false, Anchored, CFrame.new(Count * 40, 900, 0), Model
	return New
end
local function Rig(Kind)
	Count += 1
	local Model = Instance.new("Model")
	local Base, Arm = Part(Model, "Base", true), Part(Model, "Arm", false)
	local Joint
	if Kind == "Motor6D" then
		Joint = Instance.new("Motor6D")
		Joint.Part0, Joint.Part1 = Base, Arm
	else
		Joint = Instance.new("AnimationConstraint") :: any
		Joint.IsKinematic = true
		Joint.Attachment0, Joint.Attachment1 = Instance.new("Attachment", Base), Instance.new("Attachment", Arm)
	end
	Joint.Name, Joint.Parent = "Joint", Base
	return { Model = Model, Base = Base, Arm = Arm, Joint = Joint }
end
local function Off(Model)
	local At = Model.Arm.Position - Model.Base.Position
	return P.f32s(At.X, At.Y, At.Z)
end
local Out
local function Case(Name, Kind, Outside, Body)
	local One = Rig(Kind)
	if not Outside then
		One.Model.Parent = workspace
	end
	RunService.PostSimulation:Wait()
	RunService.Heartbeat:Wait()
	Out = {}
	Body(One, One.Joint)
	RunService.PostSimulation:Wait()
	print(`{Kind} {Name}:`, table.concat(Out, " | "), "then", Off(One.Model))
	One.Model:Destroy()
end
local function Say(One)
	table.insert(Out, Off(One.Model))
end
for _, Kind in { "Motor6D", "AnimationConstraint" } do
	Case("written", Kind, false, function(One, Joint)
		Joint.Transform = X
		Say(One)
	end)
	Case("written, disabled and enabled", Kind, false, function(One, Joint)
		Joint.Transform = X
		Joint.Enabled = false
		Say(One)
		Joint.Enabled = true
		Say(One)
	end)
	Case("written, base moved", Kind, false, function(One, Joint)
		Joint.Transform = X
		One.Base.CFrame += Vector3.new(0, 0, 7)
		Say(One)
	end)
	Case("written, pivoted", Kind, false, function(One, Joint)
		Joint.Transform = X
		One.Model:PivotTo(One.Model:GetPivot() + Vector3.new(0, 0, 7))
		Say(One)
	end)
	Case("written, joint out and back", Kind, false, function(One, Joint)
		Joint.Transform = X
		Joint.Parent = nil
		Joint.Parent = One.Base
		Say(One)
	end)
	Case("written, rig out and back", Kind, false, function(One, Joint)
		Joint.Transform = X
		One.Model.Parent = nil
		One.Model.Parent = workspace
		Say(One)
	end)
	Case("applied, disabled and enabled", Kind, false, function(One, Joint)
		Joint.Transform = X
		RunService.PostSimulation:Wait()
		Joint.Enabled = false
		One.Arm.CFrame = One.Base.CFrame
		Joint.Enabled = true
		Say(One)
	end)
	Case("applied, rig out and back", Kind, false, function(One, Joint)
		Joint.Transform = X
		RunService.PostSimulation:Wait()
		One.Model.Parent = nil
		Say(One)
		One.Model.Parent = workspace
		Say(One)
	end)
	Case("applied, another written, base moved", Kind, false, function(One, Joint)
		Joint.Transform = X
		RunService.PostSimulation:Wait()
		Joint.Transform = Y
		One.Base.CFrame += Vector3.new(0, 0, 7)
		Say(One)
	end)
	Case("applied, reset, base moved", Kind, false, function(One, Joint)
		Joint.Transform = X
		RunService.PostSimulation:Wait()
		Joint:ResetPropertyToDefault("Transform")
		table.insert(Out, if Joint.Transform == CFrame.identity then "Transform reset" else "Transform kept")
		Say(One)
		One.Base.CFrame += Vector3.new(0, 0, 7)
		Say(One)
	end)
	Case("applied, reset, rig out and back", Kind, false, function(One, Joint)
		Joint.Transform = X
		RunService.PostSimulation:Wait()
		Joint:ResetPropertyToDefault("Transform")
		One.Model.Parent = nil
		One.Model.Parent = workspace
		Say(One)
	end)
	Case("applied, another written outside, back 5 steps later", Kind, false, function(One, Joint)
		Joint.Transform = X
		RunService.PostSimulation:Wait()
		One.Model.Parent = nil
		Joint.Transform = Y
		for _ = 1, 5 do
			RunService.PostSimulation:Wait()
		end
		RunService.Heartbeat:Wait()
		One.Model.Parent = workspace
		Say(One)
		One.Base.CFrame += Vector3.new(0, 0, 7)
		Say(One)
	end)
	Case("applied, another written while disabled, enabled 5 steps later", Kind, false, function(One, Joint)
		Joint.Transform = X
		RunService.PostSimulation:Wait()
		Joint.Enabled = false
		Joint.Transform = Y
		for _ = 1, 5 do
			RunService.PostSimulation:Wait()
		end
		RunService.Heartbeat:Wait()
		One.Arm.CFrame = One.Base.CFrame
		Joint.Enabled = true
		Say(One)
		One.Base.CFrame += Vector3.new(0, 0, 7)
		Say(One)
	end)
	Case("written outside, put in", Kind, true, function(One, Joint)
		Joint.Transform = X
		RunService.PostSimulation:Wait()
		RunService.Heartbeat:Wait()
		Say(One)
		One.Model.Parent = workspace
		Say(One)
		One.Base.CFrame += Vector3.new(0, 0, 7)
		Say(One)
	end)
end
Case("written, C0", "Motor6D", false, function(One, Joint)
	Joint.Transform = X
	Joint.C0 = Y
	Say(One)
end)
Case("written, C1", "Motor6D", false, function(One, Joint)
	Joint.Transform = X
	Joint.C1 = Y
	Say(One)
end)
Case("written, Part1 off and back", "Motor6D", false, function(One, Joint)
	Joint.Transform = X
	Joint.Part1 = nil
	Joint.Part1 = One.Arm
	Say(One)
end)
Case("applied, C0", "Motor6D", false, function(One, Joint)
	Joint.Transform = X
	RunService.PostSimulation:Wait()
	Joint.C0 = Y
	Say(One)
end)
Case("applied, another written, C0", "Motor6D", false, function(One, Joint)
	Joint.Transform = X
	RunService.PostSimulation:Wait()
	Joint.Transform = CFrame.new(0, 0, 9)
	Joint.C0 = Y
	Say(One)
end)
Case("written, C0 before the step", "Motor6D", false, function(One, Joint)
	RunService.PreSimulation:Wait()
	Joint.Transform = X
	Joint.C0 = Y
	Say(One)
end)
Case("applied, cloned, clone put in", "AnimationConstraint", false, function(One, Joint)
	Joint.Transform = X
	RunService.PostSimulation:Wait()
	local Copy = One.Model:Clone()
	One.Model:Destroy()
	One.Model = Copy
	table.insert(Out, if Copy.Base.Joint.Transform == X then "Transform kept" else "Transform not kept")
	Copy.Parent = workspace
	Say(One)
	Copy.Base.CFrame += Vector3.new(0, 0, 7)
	Say(One)
end)
Case("written, Attachment0 off and back", "AnimationConstraint", false, function(One, Joint)
	Joint.Transform = X
	local Held = Joint.Attachment0
	Joint.Attachment0 = nil
	Joint.Attachment0 = Held
	Say(One)
end)
