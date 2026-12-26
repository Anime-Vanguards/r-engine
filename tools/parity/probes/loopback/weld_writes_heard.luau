-- parity: loopback
-- What each side hears when a server script moves an assembly by one of its parts: Changed of the root (A), of the parts welded to it (B to
-- A, C to B), and where they stand then.
local function At(Part, Offset)
	return Part.CFrame + Offset
end
local Step = Vector3.new(0, 0, 4)
local Ways = {
	{ "root", function(A) A.CFrame = At(A, Step) end },
	{ "middle", function(_, B) B.CFrame = At(B, Step) end },
	{ "leaf", function(_, _, C) C.CFrame = At(C, Step) end },
	{ "middle's Position", function(_, B) B.Position += Step end },
	{ "middle's Orientation", function(_, B) B.Orientation = Vector3.new(0, 90, 0) end },
	{ "middle's PivotTo", function(_, B) B:PivotTo(At(B, Step)) end },
	{ "middle where it stands", function(_, B) B.CFrame = B.CFrame end },
	{ "middle there and back", function(_, B) B.CFrame = At(B, Step) B.CFrame = At(B, -Step) end },
	{ "middle twice", function(_, B) B.CFrame = At(B, Step) B.CFrame = At(B, Step) end },
	{ "root, middle", function(A, B) A.CFrame = At(A, Step) B.CFrame = At(B, Step) end },
	{ "middle, root", function(A, B) B.CFrame = At(B, Step) A.CFrame = At(A, Step) end },
	{ "middle, leaf", function(_, B, C) B.CFrame = At(B, Step) C.CFrame = At(C, Step) end },
	{ "BulkMoveTo middle", function(_, B) workspace:BulkMoveTo({ B }, { At(B, Step) }, Enum.BulkMoveMode.FireAllEvents) end },
	{ "BulkMoveTo middle, CFrame only", function(_, B) workspace:BulkMoveTo({ B }, { At(B, Step) }, Enum.BulkMoveMode.FireCFrameChanged) end },
	{ "model", function(A) A.Parent:PivotTo(A.Parent:GetPivot() + Step) end },
	{ "middle, Transparency", function(_, B) B.CFrame = At(B, Step) B.Transparency = 0.5 end },
}
local Kinds = { "anchored", "loose", "WeldConstraint" }
local function Name(Kind, Index)
	return `{Kind}{Index}`
end
local function Number(Value)
	return string.format("%.2f", math.round(Value * 100) / 100 + 0)
end
local function Listen(M, List)
	for _, Part in { M:WaitForChild("A", 30), M:WaitForChild("B", 30), M:WaitForChild("C", 30) } do
		Part.Changed:Connect(function(Key)
			table.insert(List, `{Part.Name} {Key}`)
		end)
	end
end
local function Tell(M, List)
	local Origin = M:GetAttribute("Origin")
	local Places = {}
	for _, Key in { "A", "B", "C" } do
		local Offset = M[Key].Position - Origin
		table.insert(Places, `{Number(Offset.X)} {Number(Offset.Z)}`)
	end
	return `{if #List == 0 then "nothing" else table.concat(List, ", ")} | {table.concat(Places, " | ")}`
end
--- server
workspace.Gravity = 0
local Models = {}
for KindIndex, Kind in Kinds do
	for Index, Way in Ways do
		local M = Instance.new("Model")
		M.Name = Name(Kind, Index)
		local Origin = Vector3.new(Index * 40, 50, KindIndex * 80)
		M:SetAttribute("Origin", Origin)
		for PartIndex, Key in { "A", "B", "C" } do
			local Part = Instance.new("Part")
			Part.Name = Key
			Part.Size = Vector3.one * (if Key == "A" then 4 else 2)
			Part.Position = Origin + Vector3.new(0, 0, (PartIndex - 1) * 6)
			Part.Anchored = Key == "A" and Kind ~= "loose"
			Part.Parent = M
		end
		for _, Pair in { { "A", "B" }, { "B", "C" } } do
			local Joint = Instance.new(if Kind == "WeldConstraint" then "WeldConstraint" else "Weld")
			Joint.Part0, Joint.Part1 = M[Pair[1]], M[Pair[2]]
			if Joint:IsA("Weld") then
				Joint.C0 = CFrame.new(0, 0, 6)
			end
			Joint.Parent = M
		end
		M.Parent = workspace
		if Kind == "loose" then
			M.A:SetNetworkOwner(nil)
		end
		Models[Kind .. Index] = M
	end
end
P.meet("made")
P.meet("listening")
local Heard = {}
for _, Kind in Kinds do
	for Index in Ways do
		local List = {}
		Heard[Kind .. Index] = List
		Listen(Models[Kind .. Index], List)
	end
end
for _, Kind in Kinds do
	for Index, Way in Ways do
		local M = Models[Kind .. Index]
		Way[2](M.A, M.B, M.C)
	end
end
task.wait()
task.wait()
for _, Kind in Kinds do
	for Index, Way in Ways do
		print(`{Kind}, {Way[1]}:`, Tell(Models[Kind .. Index], Heard[Kind .. Index]))
	end
end
P.meet("done")
P.meet("over")
--- client
P.meet("made")
local Models, Heard = {}, {}
for _, Kind in Kinds do
	for Index in Ways do
		local M, List = workspace:WaitForChild(Name(Kind, Index), 30), {}
		Models[Kind .. Index], Heard[Kind .. Index] = M, List
		Listen(M, List)
	end
end
for _ = 1, 10 do
	task.wait()
end
for _, List in Heard do
	table.clear(List)
end
P.meet("listening")
P.meet("done")
for _ = 1, 30 do
	task.wait()
end
for _, Kind in Kinds do
	for Index, Way in Ways do
		print(`{Kind}, {Way[1]}:`, Tell(Models[Kind .. Index], Heard[Kind .. Index]))
	end
end
P.meet("over")
