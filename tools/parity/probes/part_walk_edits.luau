-- How an assembly's tree changes as its welds are switched off and on, with another assembly beside it, and with a rod from one of its
-- parts to a bigger or a smaller part: each read is the walk from the root, the welds left out, and the hub's joints.
-- members: BasePart:GetConnectedParts, BasePart:GetJoints, JointInstance.Active, BasePart.AssemblyRootPart
-- parity: physics=on
P.sync()
workspace.Gravity = 0
local Spot = 0
local function Part(Name, Size)
	Spot += 1
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Size = Vector3.one * Size
	Made.CanCollide, Made.CanTouch, Made.CanQuery = false, false, false
	Made.CFrame = CFrame.new(300 + 6 * (Spot % 200), 80, 60)
	return Made
end
local function Names(List)
	local Out = {}
	for _, Each in List do
		table.insert(Out, Each.Name)
	end
	return table.concat(Out, "")
end
local function Walk(Side)
	local Root = Side.Hub.AssemblyRootPart
	local Out = Names(Root:GetConnectedParts(true)) .. "/"
	local Left = {}
	for _, Pair in Side.Edges do
		local Weld = Side.Welds[Pair]
		if Weld.Enabled and not Weld.Active then
			table.insert(Left, Pair)
		end
	end
	return Out .. table.concat(Left, ".") .. "/" .. Names(Side.Hub:GetJoints())
end
local Rng = Random.new(77123)
local function Graph(Text, Extra)
	local Letters = string.split(Text, "")
	Rng:Shuffle(Letters)
	local Side = { By = {}, Edges = {}, Welds = {}, Letters = Letters }
	local Has = {}
	for _, Letter in Letters do
		Side.By[Letter] = Part(Letter, if Letter == "H" or Letter == "h" then 3 else 1)
		Side.By[Letter].Parent = workspace
	end
	local function Join(First, Second)
		if First ~= Second and not Has[First .. Second] and not Has[Second .. First] then
			Has[First .. Second] = true
			table.insert(Side.Edges, First .. Second)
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
	for _ = 1, Extra do
		Join(Letters[Rng:NextInteger(1, #Letters)], Letters[Rng:NextInteger(1, #Letters)])
	end
	Rng:Shuffle(Side.Edges)
	for _, Pair in Side.Edges do
		local Weld = Instance.new("Weld")
		Weld.Name = Pair .. " "
		Weld.Part0, Weld.Part1 = Side.By[string.sub(Pair, 1, 1)], Side.By[string.sub(Pair, 2, 2)]
		Weld.C0 = Weld.Part0.CFrame:ToObjectSpace(Weld.Part1.CFrame)
		Weld.Parent = Weld.Part0
		Side.Welds[Pair] = Weld
	end
	Side.Hub = Side.By.H or Side.By.h
	return Side
end
local function Clear(Side)
	for _, Each in Side.By do
		Each:Destroy()
	end
end
-- two assemblies, one's weld off and on at a time
for Index = 1, 24 do
	local One, Two = Graph("HABCDE", Rng:NextInteger(0, 2)), Graph("habcd", Rng:NextInteger(0, 1))
	print(`pair {Index} parts {table.concat(One.Letters)} {table.concat(Two.Letters)} welds {table.concat(One.Edges, " ")} | {table.concat(Two.Edges, " ")}`)
	print("  start", Walk(One), Walk(Two))
	for _ = 1, 5 do
		local Side = if Rng:NextInteger(1, 3) == 1 then Two else One
		local Pair = Side.Edges[Rng:NextInteger(1, #Side.Edges)]
		Side.Welds[Pair].Enabled = false
		print("  off", Pair, Walk(One), Walk(Two))
		Side.Welds[Pair].Enabled = true
		print("  on", Pair, Walk(One), Walk(Two))
	end
	Clear(One)
	Clear(Two)
	if Index % 6 == 0 then
		task.wait()
	end
end
-- one assembly, a rod from one of its parts to a bigger part or to a small one
for Index = 1, 24 do
	local One = Graph("HABCD", Rng:NextInteger(0, 1))
	local Other = Part("Z", if Index % 3 == 0 then 1 else 5)
	Other.Parent = workspace
	local To = One.Letters[Rng:NextInteger(1, #One.Letters)]
	local Rod = Instance.new("RodConstraint")
	local A, B = Instance.new("Attachment"), Instance.new("Attachment")
	A.Parent, B.Parent = One.By[To], Other
	Rod.Attachment0, Rod.Attachment1 = A, B
	print(`rod {Index} parts {table.concat(One.Letters)} welds {table.concat(One.Edges, " ")} to {To} {if Index % 3 == 0 then "small" else "big"}`)
	print("  start", Walk(One))
	Rod.Parent = Other
	print("  rod", Walk(One))
	for _ = 1, 3 do
		local Pair = One.Edges[Rng:NextInteger(1, #One.Edges)]
		One.Welds[Pair].Enabled = false
		print("  off", Pair, Walk(One))
		One.Welds[Pair].Enabled = true
		print("  on", Pair, Walk(One))
	end
	Rod.Enabled = false
	print("  rod off", Walk(One))
	Rod.Enabled = true
	print("  rod on", Walk(One))
	Clear(One)
	Other:Destroy()
	if Index % 8 == 0 then
		task.wait()
	end
end
workspace.Gravity = 196.2
