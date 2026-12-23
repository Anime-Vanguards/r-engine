-- GetConnectedParts(true)'s order and AssemblyRootPart in free assemblies that a constraint (hinge, rope, rod, ball socket) also holds to
-- a part outside them: which part the list starts from, read as the joints are made, after whole steps, with the constraint switched
-- off and on again. part_walks.luau, part_trees.luau and part_connected.luau have the assemblies with no such constraint.
-- parity: physics=on
P.sync()
local RunService = game:GetService("RunService")
local Gravity = workspace.Gravity
workspace.Gravity = 0
local Spot = 0
local KINDS = { W = "WeldConstraint", w = "Weld", H = "HingeConstraint", R = "RopeConstraint", D = "RodConstraint", B = "BallSocketConstraint" }
local function Names(List)
	local Out = {}
	for _, X in List do
		table.insert(Out, X.Name)
	end
	return table.concat(Out, ",")
end
local function Steps(Count)
	for _ = 1, Count do
		RunService.PostSimulation:Wait()
	end
end
-- Parts in the order they are made ("*" anchored, "+" bigger), joints in the order they are made, "<kind>:<from><to>"
local function Case(Label, Made, Joints)
	local Folder = Instance.new("Folder")
	Folder.Parent = workspace
	local By, Order, Outside = {}, {}, {}
	for Text in string.gmatch(Made, "%S+") do
		Spot += 1
		local X = Instance.new("Part")
		X.Name = string.sub(Text, 1, 1)
		X.Size = if string.find(Text, "+", 1, true) then Vector3.new(3, 3, 3) else Vector3.new(2, 2, 2)
		X.CFrame = CFrame.new(Spot * 4, 600, 300)
		X.Anchored = string.find(Text, "*", 1, true) ~= nil
		X.CanCollide, X.CanTouch, X.CanQuery = false, false, false
		X.Parent = Folder
		if RunService:IsServer() and not X.Anchored then
			X:SetNetworkOwner(nil)
		end
		By[X.Name] = X
		table.insert(Order, X)
	end
	for Text in string.gmatch(Joints, "%S+") do
		local Kind, A, B = KINDS[string.sub(Text, 1, 1)], By[string.sub(Text, 3, 3)], By[string.sub(Text, 4, 4)]
		local J = Instance.new(Kind) :: any
		J.Name = Text
		if Kind == "WeldConstraint" or Kind == "Weld" then
			if Kind == "Weld" then
				J.C0 = A.CFrame:ToObjectSpace(B.CFrame)
			end
			J.Part0, J.Part1 = A, B
		else
			local A0, A1 = Instance.new("Attachment"), Instance.new("Attachment")
			A0.Parent, A1.Parent = A, B
			J.Attachment0, J.Attachment1 = A0, A1
			table.insert(Outside, J)
		end
		J.Parent = A
	end
	local function Read(Stage)
		local Out = {}
		for _, X in Order do
			table.insert(Out, `{X.Name} root {X.AssemblyRootPart.Name} all {Names(X:GetConnectedParts(true))} own {Names(X:GetConnectedParts())}`)
		end
		print(Label, Stage, table.concat(Out, " | "))
	end
	Read("made")
	Steps(4)
	Read("stepped")
	if #Outside > 0 then
		for _, J in Outside do
			J.Enabled = false
		end
		Read("off")
		Steps(4)
		Read("off-stepped")
		for _, J in Outside do
			J.Enabled = true
		end
		Read("on")
		Steps(4)
		Read("on-stepped")
	end
	Folder:Destroy()
end

Case("pair", "A B", "W:AB")
Case("pair-weld", "A B", "w:AB")
Case("hinge-from-first", "A B C", "H:AC W:AB")
Case("hinge-from-second", "A B C", "H:BC W:AB")
Case("hinge-to-first", "A B C", "H:CA W:AB")
Case("hinge-after", "A B C", "W:AB H:AC")
Case("outside-made-first", "C A B", "H:AC W:AB")
Case("rope-from-first", "A B C", "R:AC W:AB")
Case("rod-from-first", "A B C", "D:AC W:AB")
Case("ball-from-second", "A B C", "B:BC W:AB")
Case("hinge-and-weld", "A B C", "H:AC w:AB")
Case("outside-anchored", "A B C*", "H:AC W:AB")
Case("outside-bigger", "A B C+", "H:AC W:AB")
Case("first-bigger", "A+ B C", "H:BC W:AB")
Case("second-bigger", "A B+ C", "H:AC W:AB")
Case("chain", "A B C", "W:AB W:BC")
Case("chain-hinge-start", "A B C D", "W:AB W:BC H:AD")
Case("chain-hinge-middle", "A B C D", "W:AB W:BC H:BD")
Case("chain-hinge-end", "A B C D", "W:AB W:BC H:CD")
Case("star", "H A B C", "W:HA W:HB W:HC")
Case("star-hinge", "H A B C X", "W:HA W:HB W:HC H:HX")
Case("star-hinge-leaf", "H A B C X", "W:HA W:HB W:HC H:BX")
Case("two-pairs", "A B C D", "W:AB W:CD H:BC")
Case("two-constraints", "A B C D", "H:AC R:BD W:AB")
Case("hub", "H S T U V", "H:HS R:HT W:HU D:HV")
Case("hub-no-hinge", "H T U V", "R:HT W:HU D:HV")
workspace.Gravity = Gravity
