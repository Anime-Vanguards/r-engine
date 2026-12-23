-- Which joint a cycle of welds leaves out of its assembly's tree when the joints were made, given their parts, parented, switched
-- off and on or moved in different orders, and seeded random graphs taken into the Workspace whole, cloned, and out and back.
-- members: BasePart:GetConnectedParts, BasePart:GetJoints, JointInstance.Active
P.sync()
workspace.Gravity = 0
local Spot = 0
local function Part(Name, Big)
	Spot += 1
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Size = if Big then Vector3.new(3, 3, 3) else Vector3.new(1, 1, 1)
	Made.CanCollide, Made.CanTouch, Made.CanQuery = false, false, false
	Made.CFrame = CFrame.new(300 + 3 * (Spot % 200), 80, 60)
	return Made
end
local function Names(List)
	local Out = {}
	for _, Each in List do
		table.insert(Out, Each.Name)
	end
	return table.concat(Out, ",")
end
local function Report(Label, Model, Edges)
	local Hub = Model:FindFirstChild("H")
	local Left = {}
	for _, Pair in Edges do
		local Weld = Model:FindFirstChild(Pair, true)
		if Weld and not Weld.Active then
			table.insert(Left, Pair)
		end
	end
	print(Label, Hub.AssemblyRootPart.Name, Names(Hub:GetConnectedParts(true)), "H", Names(Hub:GetJoints()), "left out", table.concat(Left, ","))
end
local function Name(Weld, By, Pair)
	local A, B = By[string.sub(Pair, 1, 1)], By[string.sub(Pair, 2, 2)]
	Weld.Part0, Weld.Part1 = A, B
	Weld.C0 = A.CFrame:ToObjectSpace(B.CFrame)
end

-- a square H A X B: HA and HB are always in the tree, AX or BX is left out
local ORDERS = { { "AX", "BX" }, { "BX", "AX" } }
local function Square(Label, Mode, Making, Naming, Parenting, After)
	local Model, By = Instance.new("Model"), {}
	for _, Letter in { "H", "A", "X", "B" } do
		By[Letter] = Part(Letter, Letter == "H")
		By[Letter].Parent = Model
	end
	if Mode == "placed" then
		Model.Parent = workspace
	end
	local Welds = {}
	for _, Pair in { "HA", "HB", Making[1], Making[2] } do
		Welds[Pair] = Instance.new("Weld")
		Welds[Pair].Name = Pair
	end
	for _, Pair in { "HA", "HB", Naming[1], Naming[2] } do
		Name(Welds[Pair], By, Pair)
	end
	for _, Pair in { "HA", "HB", Parenting[1], Parenting[2] } do
		Welds[Pair].Parent = By[string.sub(Pair, 1, 1)]
	end
	if Mode == "model" then
		Model.Parent = workspace
	end
	if After then
		After(Model, Welds, By)
	end
	Report(Label .. " " .. Mode, Model, { "HA", "HB", "AX", "BX" })
	Model:Destroy()
end
for _, Mode in { "placed", "model" } do
	for _, Making in ORDERS do
		for _, Naming in ORDERS do
			for _, Parenting in ORDERS do
				Square(`made {Making[1]} named {Naming[1]} parented {Parenting[1]}`, Mode, Making, Naming, Parenting)
			end
		end
	end
	local First = ORDERS[1]
	local Steps = {
		{ "AX off and on", function(_, Welds) Welds.AX.Enabled = false Welds.AX.Enabled = true end },
		{ "AX out and back", function(_, Welds, By) Welds.AX.Parent = nil Welds.AX.Parent = By.A end },
		{ "AX under another part", function(_, Welds, By) Welds.AX.Parent = By.B end },
		{ "AX off X and back", function(_, Welds, By) Welds.AX.Part1 = nil Welds.AX.Part1 = By.X end },
		{ "AX turned round", function(_, Welds, By) Welds.AX.Part0, Welds.AX.Part1 = By.X, By.A end },
		{ "AX off, a frame, on", function(_, Welds) Welds.AX.Enabled = false task.wait() Welds.AX.Enabled = true task.wait() end },
		{ "A out and back", function(Model, _, By) By.A.Parent = nil By.A.Parent = Model end },
		{ "X out and back", function(Model, _, By) By.X.Parent = nil By.X.Parent = Model end },
		{ "the model out and back", function(Model) Model.Parent = nil Model.Parent = workspace end },
		{ "the model out, a frame, back", function(Model) Model.Parent = nil task.wait() Model.Parent = workspace task.wait() end },
	}
	for _, Step in Steps do
		Square(Step[1], Mode, First, First, First, Step[2])
	end
end

-- seeded random graphs: a random tree and one to three more welds, the parts in a random order
local Rng = Random.new(20261223)
for Index = 1, 48 do
	local Letters = string.split(string.sub("H,A,B,C,D,E,F", 1, 2 * Rng:NextInteger(4, 7) - 1), ",")
	Rng:Shuffle(Letters)
	local Model, By, Edges, Has = Instance.new("Model"), {}, {}, {}
	for _, Letter in Letters do
		By[Letter] = Part(Letter, Letter == "H")
		By[Letter].Parent = Model
	end
	local function Join(First, Second)
		if First ~= Second and not Has[First .. Second] and not Has[Second .. First] then
			Has[First .. Second] = true
			table.insert(Edges, First .. Second)
		end
	end
	for At = 2, #Letters do
		local Other = Letters[Rng:NextInteger(1, At - 1)]
		if Rng:NextInteger(1, 2) == 1 then
			Join(Letters[At], Other)
		else
			Join(Other, Letters[At])
		end
	end
	for _ = 1, Rng:NextInteger(1, 3) do
		Join(Letters[Rng:NextInteger(1, #Letters)], Letters[Rng:NextInteger(1, #Letters)])
	end
	Rng:Shuffle(Edges)
	for _, Pair in Edges do
		local Weld = Instance.new("Weld")
		Weld.Name = Pair
		Name(Weld, By, Pair)
		Weld.Parent = By[string.sub(Pair, 1, 1)]
	end
	print("graph", Index, "parts", table.concat(Letters), "welds", table.concat(Edges, " "))
	local Copy = if Index % 3 == 0 then Model:Clone() else nil
	Model.Parent = workspace
	Report("graph " .. Index, Model, Edges)
	if Index % 3 == 1 then
		Model.Parent = nil
		Model.Parent = workspace
		Report("graph " .. Index .. " out and back", Model, Edges)
	end
	Model:Destroy()
	if Copy then
		Copy.Parent = workspace
		Report("graph " .. Index .. " cloned", Copy, Edges)
		Copy:Destroy()
	end
	if Index % 8 == 0 then
		task.wait()
	end
end
workspace.Gravity = 196.2
