-- When a joint moves its parts (src/world/joints.rs): two parts stand 10 studs from where their joint would put them, two writes follow
-- each other that each make another part the root, and something may be read between them. The part the first write moves is at its old
-- place for the second one unless something had it placed: "at A" for an assembly that ends where the first part stood, "at B" for one
-- that ends where the second did.
P.sync()
workspace.Gravity = 0
local Other = Instance.new("Part")
Other.Anchored = true
Other.Position = Vector3.new(0, 500, 0)
Other.Parent = workspace
local At = 0
local function Pair(AnchoredA, AnchoredB)
	At += 40
	local M = Instance.new("Model")
	local A, B = Instance.new("Part"), Instance.new("Part")
	A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
	A.Anchored, B.Anchored = AnchoredA, AnchoredB
	A.Position, B.Position = Vector3.new(At, 50, 0), Vector3.new(At, 50, 13)
	A.Parent, B.Parent = M, M
	M.Parent = workspace
	return A, B, M
end
local function Join(Kind, A, B)
	local Joint = Instance.new(Kind)
	Joint.Part0, Joint.Part1 = A, B
	if Kind == "Weld" then
		Joint.C0 = CFrame.new(0, 0, 3)
	end
	Joint.Parent = A
	return Joint
end
local function Where(A, B)
	local AtA, AtB = A.Position, B.Position
	local Place = if AtA.Z == 0 then "at A" elseif AtB.Z == 13 then "at B" else "elsewhere"
	return Place .. (if math.abs((AtB - AtA).Magnitude - 3) < 1e-3 then "" else ", apart")
end
local Between = {
	{ "nothing", function() end },
	{ "A.CFrame", function(A) return A.CFrame end },
	{ "B.CFrame", function(_, B) return B.CFrame end },
	{ "A.Position", function(A) return A.Position end },
	{ "A.Orientation", function(A) return A.Orientation end },
	{ "another part's CFrame", function() return Other.CFrame end },
	{ "A.Size", function(A) return A.Size end },
	{ "A.Anchored", function(A) return A.Anchored end },
	{ "A.AssemblyRootPart", function(A) return A.AssemblyRootPart end },
	{ "A.AssemblyMass", function(A) return A.AssemblyMass end },
	{ "A.AssemblyCenterOfMass", function(A) return A.AssemblyCenterOfMass end },
	{ "A.AssemblyLinearVelocity", function(A) return A.AssemblyLinearVelocity end },
	{ "A.CenterOfMass", function(A) return A.CenterOfMass end },
	{ "A:GetMass()", function(A) return A:GetMass() end },
	{ "A:IsGrounded()", function(A) return A:IsGrounded() end },
	{ "A:GetConnectedParts(true)", function(A) return A:GetConnectedParts(true) end },
	{ "A:GetJoints()", function(A) return A:GetJoints() end },
	{ "A:GetTouchingParts()", function(A) return A:GetTouchingParts() end },
	{ "A:GetPivot()", function(A) return A:GetPivot() end },
	{ "the model's GetPivot()", function(_, _, M) return M:GetPivot() end },
	{ "the model's GetExtentsSize()", function(_, _, M) return M:GetExtentsSize() end },
	{ "a ray elsewhere", function() return workspace:Raycast(Vector3.new(0, 510, 0), Vector3.new(0, -20, 0)) end },
	{ "a box elsewhere", function() return workspace:GetPartBoundsInBox(CFrame.new(0, 500, 0), Vector3.one) end },
	{ "another part's Position written", function() Other.Position += Vector3.xAxis end },
	{ "a clone of A", function(A) return A:Clone() end },
	{ "a wait", function() task.wait() end },
	{ "a deferred thread", function()
		local Thread = coroutine.running()
		task.defer(function() task.spawn(Thread) end)
		coroutine.yield()
	end },
}
local Writes = {
	{ "Weld, both anchored, A freed then B", "Weld", true, true, function(A) A.Anchored = false end, function(_, B) B.Anchored = false end },
	{ "Weld, both anchored, B freed then A", "Weld", true, true, function(_, B) B.Anchored = false end, function(A) A.Anchored = false end },
	{ "Weld on two loose parts, then B anchored", "Weld", false, false, nil, function(_, B) B.Anchored = true end },
	{ "Weld on two loose parts, then B first by RootPriority", "Weld", false, false, nil, function(_, B) B.RootPriority = 5 end },
	{ "Weld on two loose parts, then B bigger", "Weld", false, false, nil, function(_, B) B.Size = Vector3.one * 6 end },
}
for Index, Write in Writes do
	local Label, Kind, AnchoredA, AnchoredB, First, Second = table.unpack(Write, 1, 6)
	for Row, Read in Between do
		if Index > 2 and Row > 3 and Read[1] ~= "a wait" then
			continue
		end
		local A, B, M = Pair(AnchoredA, AnchoredB)
		Join(Kind, A, B)
		if First then
			First(A, B)
		end
		Read[2](A, B, M)
		Second(A, B)
		print(Label .. ", " .. Read[1] .. " between:", Where(A, B))
		M:Destroy()
	end
end
-- (three in a row, as a loop over a model's parts frees them: the first, the middle or the last of a chain the biggest)
for Big = 1, 3 do
	for _, Reads in { false, true } do
		At += 40
		local M = Instance.new("Model")
		local Parts = {}
		for I = 1, 3 do
			local Made = Instance.new("Part")
			Made.Size = Vector3.one * (if I == Big then 4 else 2)
			Made.Anchored = true
			Made.Position = Vector3.new(At, 50, 13 * I)
			Made.Parent = M
			Parts[I] = Made
		end
		M.Parent = workspace
		Join("Weld", Parts[1], Parts[2])
		Join("Weld", Parts[2], Parts[3])
		for _, Each in Parts do
			Each.Anchored = false
			if Reads then
				local _ = Each.CFrame
			end
		end
		print("a chain of three, the biggest " .. Big .. (if Reads then ", each read" else "") .. ":", Parts[1].Position.Z, Parts[2].Position.Z, Parts[3].Position.Z)
		M:Destroy()
	end
end
