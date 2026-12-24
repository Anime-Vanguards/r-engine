-- BreakJoints and a WeldConstraint, for a recording: whether a part's BreakJoints takes a WeldConstraint out of the tree, by where the
-- constraint sits (under the part, under the other part, elsewhere), which of its parts the part is, whether the part has other joints,
-- and whether the break comes in the frame the constraint was made or a step later. A Studio 0.751 play test's server keeps it
-- here, switched off, and in part_methods.luau, and takes it out in rigid_constraints.luau, every time; with no Studio around it a
-- server takes it out here too, and every client does. So what becomes of the constraint prints on lines of its own.
-- members: BasePart:GetJoints
local Gravity = workspace.Gravity
workspace.Gravity = 0
local Spot = 0
local function Part(Name, Parent)
	Spot += 1
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Size = Vector3.new(1, 1, 1)
	Made.CanCollide = false
	Made.CanTouch = false
	Made.CanQuery = false
	Made.CFrame = CFrame.new(500 + 3 * Spot, 80, 40)
	Made.Parent = Parent
	return Made
end
local function Names(List)
	local Out = {}
	for _, Each in List do
		table.insert(Out, Each.Name)
	end
	table.sort(Out)
	return "{" .. table.concat(Out, ",") .. "}"
end
local function Case(Label, Home, First, Extra, Later, ViaModel)
	local Folder = Instance.new(if ViaModel then "Model" else "Folder")
	Folder.Name = "Case"
	Folder.Parent = workspace
	local P, Q = Part("P", Folder), Part("Q", Folder)
	local Weld = Instance.new("WeldConstraint")
	Weld.Name = "WC"
	if First == "P" then
		Weld.Part0, Weld.Part1 = P, Q
	else
		Weld.Part0, Weld.Part1 = Q, P
	end
	Weld.Parent = if Home == "P" then P elseif Home == "Q" then Q else Folder
	if Extra then
		local R = Part("R", Folder)
		local Other = Instance.new("Weld")
		Other.Name = "W"
		Other.Part0, Other.Part1 = P, R
		Other.C0 = P.CFrame:ToObjectSpace(R.CFrame)
		Other.Parent = P
	end
	if Later then
		task.wait()
	end
	local Before = Names(P:GetJoints())
	local ActiveBefore = Weld.Active
	if ViaModel then
		(Folder :: any):BreakJoints()
	else
		P:BreakJoints()
	end
	print(Label .. " before " .. Before .. " active " .. tostring(ActiveBefore) .. " active-after " .. tostring(Weld.Active)
		.. " after " .. Names(P:GetJoints()) .. " parts " .. tostring(Weld.Part0 and Weld.Part0.Name) .. " " .. tostring(Weld.Part1 and Weld.Part1.Name))
	print("WeldConstraint: " .. Label .. " kept " .. tostring(Weld.Parent ~= nil) .. " enabled " .. tostring(Weld.Enabled))
	task.wait()
	print(Label .. " a step later active " .. tostring(Weld.Active) .. " after " .. Names(P:GetJoints()))
	print("WeldConstraint: " .. Label .. " a step later kept " .. tostring(Weld.Parent ~= nil))
	Folder:Destroy()
end
Case("under-part", "P", "P", false, false)
Case("under-other", "Q", "P", false, false)
Case("under-other-swapped", "Q", "Q", false, false)
Case("under-part-swapped", "P", "Q", false, false)
Case("in-folder", "F", "P", false, false)
Case("under-part-with-weld", "P", "P", true, false)
Case("under-other-with-weld", "Q", "P", true, false)
Case("under-part-later", "P", "P", false, true)
Case("under-other-later", "Q", "P", false, true)
Case("model-under-part", "P", "P", false, false, true)
Case("model-under-other", "Q", "P", false, false, true)
workspace.Gravity = Gravity
