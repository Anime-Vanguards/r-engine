-- When a joint moves its parts (src/world/joints.rs), after weld_places_late.luau: what a part does that is still to be moved when its
-- joint goes, when the root was moved by a CFrame write or the joint by a C0 write, and what else has it placed. Each time the last
-- write is one that keeps the second part (B) where it stands: at its old place, or at the one the joint gives it.
P.sync()
workspace.Gravity = 0
local At = 0
local function Pair(AnchoredA, AnchoredB)
	At += 40
	local M = Instance.new("Model")
	local A, B = Instance.new("Part"), Instance.new("Part")
	A.Name, B.Name = "A", "B"
	A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
	A.Anchored, B.Anchored = AnchoredA, AnchoredB
	A.Position, B.Position = Vector3.new(At, 50, 0), Vector3.new(At, 50, 13)
	local Mark = Instance.new("Attachment")
	Mark.Name = "Mark"
	Mark.Parent = B
	A.Parent, B.Parent = M, M
	M.PrimaryPart = A
	M.Parent = workspace
	return A, B, M
end
local function Weld(A, B)
	local Joint = Instance.new("Weld")
	Joint.Part0, Joint.Part1 = A, B
	Joint.C0 = CFrame.new(0, 0, 3)
	Joint.Parent = A
	return Joint
end
local function Show(Label, A, B)
	print(Label .. ":", "A", A.Position.Z, "B", B.Position.Z)
end
local Far = Vector3.new(0, 0, 100)
-- a loose pair, its joint made, and the last write; with B read before that write, and without
local Last = {
	{ "switched off", function(_, _, J) J.Enabled = false end },
	{ "joint destroyed", function(_, _, J) J:Destroy() end },
	{ "Part1 cleared", function(_, _, J) J.Part1 = nil end },
	{ "Part0 cleared", function(_, _, J) J.Part0 = nil end },
	{ "A destroyed", function(A) A:Destroy() end },
	{ "A taken out", function(A) A.Parent = nil end },
	{ "B taken out", function(_, B) B.Parent = nil end },
	{ "both taken out", function(_, _, _, M) M.Parent = nil end },
	{ "B anchored", function(_, B) B.Anchored = true end },
	{ "B first", function(_, B) B.RootPriority = 5 end },
	{ "A anchored", function(A) A.Anchored = true end },
	{ "C0 written", function(_, _, J) J.C0 = CFrame.new(0, 0, 30) end },
}
local Before = {
	{ "joined", function() end },
	{ "joined, A's CFrame", function(A, B) local _ = B.CFrame A.CFrame += Far end },
	{ "joined, A's Position", function(A, B) local _ = B.CFrame A.Position += Far end },
	{ "joined, the model pivoted", function(_, B, _, M) local _ = B.CFrame M:PivotTo(M:GetPivot() + Far) end },
	{ "joined, the model moved by TranslateBy", function(_, B, _, M) local _ = B.CFrame M:TranslateBy(Far) end },
	{ "joined, A moved in bulk", function(A, B) local _ = B.CFrame workspace:BulkMoveTo({ A }, { A.CFrame + Far }) end },
	{ "joined, C0", function(_, B, J) local _ = B.CFrame J.C0 = CFrame.new(0, 0, 60) end },
}
for _, First in Before do
	for _, Then in Last do
		for _, Reads in { false, true } do
			local A, B, M = Pair(false, false)
			local J = Weld(A, B)
			First[2](A, B, J, M)
			if Reads then
				local _ = B.CFrame
			end
			Then[2](A, B, J, M)
			Show(First[1] .. (if Reads then ", B read, " else ", ") .. Then[1], A, B)
			M:Destroy()
		end
	end
end
-- what else places B: a loose pair joined, one of these, then B anchored
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local Others = {
	{ "B.ExtentsCFrame", function(_, B) return B.ExtentsCFrame end },
	{ "B.ExtentsSize", function(_, B) return B.ExtentsSize end },
	{ "B:GetClosestPointOnSurface()", function(_, B) return B:GetClosestPointOnSurface(Vector3.zero) end },
	{ "B:GetVelocityAtPosition()", function(_, B) return B:GetVelocityAtPosition(Vector3.zero) end },
	{ "B.PivotOffset", function(_, B) return B.PivotOffset end },
	{ "B.Mark.CFrame", function(_, B) return B.Mark.CFrame end },
	{ "B.Mark.WorldPosition", function(_, B) return B.Mark.WorldPosition end },
	{ "B.Mark.WorldCFrame", function(_, B) return B.Mark.WorldCFrame end },
	{ "B's velocity written", function(_, B) B.AssemblyLinearVelocity = Vector3.xAxis B.AssemblyLinearVelocity = Vector3.zero end },
	{ "B:ApplyImpulse()", function(_, B) B:ApplyImpulse(Vector3.zero) end },
	{ "B.CanCollide written", function(_, B) B.CanCollide = false end },
	{ "B.Massless written", function(_, B) B.Massless = true end },
	{ "B.Shape written", function(_, B) B.Shape = Enum.PartType.Ball end },
	{ "B.Material written", function(_, B) B.Material = Enum.Material.Ice end },
	{ "B.CustomPhysicalProperties written", function(_, B) B.CustomPhysicalProperties = PhysicalProperties.new(2, 0.3, 0.5) end },
	{ "B.Name written", function(_, B) B.Name = "Other" end },
	{ "B.Parent written", function(_, B) B.Parent = Folder end },
	{ "a part made", function()
		local Made = Instance.new("Part")
		Made.Anchored = true
		Made.Position = Vector3.new(0, 900, 0)
		Made.Parent = Folder
	end },
	{ "a sphere asked for elsewhere", function() return workspace:GetPartBoundsInRadius(Vector3.new(0, 5000, 0), 1) end },
	{ "a thread spawned", function() task.spawn(function() end) end },
	{ "a function invoked", function()
		local Bind = Instance.new("BindableFunction")
		Bind.OnInvoke = function() return 1 end
		return Bind:Invoke()
	end },
	{ "B:GetPropertyChangedSignal()", function(_, B) return B:GetPropertyChangedSignal("CFrame") end },
	{ "B:SetNetworkOwner()", function(_, B) B:SetNetworkOwner(nil) end },
	{ "a second joint made", function(A, B)
		local J = Instance.new("WeldConstraint")
		J.Part0, J.Part1 = A, B
		J.Parent = A
	end },
	{ "a NoCollisionConstraint made", function(A, B)
		local J = Instance.new("NoCollisionConstraint")
		J.Part0, J.Part1 = A, B
		J.Parent = A
	end },
	{ "the model scaled", function(_, _, M) M:ScaleTo(1) end },
	{ "the model's box", function(_, _, M) return M:GetBoundingBox() end },
	{ "the model cloned", function(_, _, M) return M:Clone() end },
}
for _, Each in Others do
	local A, B, M = Pair(false, false)
	Weld(A, B)
	local Ok = pcall(Each[2], A, B, M)
	B.Anchored = true
	Show("joined, " .. Each[1] .. (if Ok then "" else " (refused)") .. ", B anchored", A, B)
	B.Parent = M
	M:Destroy()
end
-- threads that follow each other: of one resumption, of one signal, spawned
local Pairs = {}
for I = 1, 3 do
	Pairs[I] = { Pair(false, false) }
end
task.defer(function() Weld(Pairs[1][1], Pairs[1][2]) end)
task.defer(function() Pairs[1][2].Anchored = true end)
task.wait()
task.wait()
Show("joined and anchored by two deferred threads", Pairs[1][1], Pairs[1][2])
local Signal = Instance.new("BindableEvent")
Signal.Event:Connect(function() Pairs[2][2].Anchored = true end)
Signal.Event:Connect(function() Weld(Pairs[2][1], Pairs[2][2]) end)
Signal:Fire()
task.wait()
task.wait()
Show("joined and anchored by two connections", Pairs[2][1], Pairs[2][2])
task.spawn(function() Weld(Pairs[3][1], Pairs[3][2]) end)
task.spawn(function() Pairs[3][2].Anchored = true end)
Show("joined and anchored by two spawned threads", Pairs[3][1], Pairs[3][2])
