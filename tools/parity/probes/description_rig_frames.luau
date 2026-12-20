-- Where the parts of Players:CreateHumanoidModelFromDescriptionAsync's R15 rig are, to the last float32 digit, beside the Handles
-- joined to them (src/lua/rigs.luau, src/world/joints.rs): each part's CFrame as the rig is made, turned to its pivot and put in the
-- Workspace, the CFrames of the attachments each of its joints meets at, and for an accessory each Handle's CFrame, the part it
-- meets and where their two attachments are. The rigs are those of humanoid_accessory_welds.luau, whose Handles' last digits follow
-- from these, and one whose parts are not anchored, as humanoid_accessories.luau's. Blank descriptions: no avatar is loaded.
-- The "made" lines prove nothing about r-engine: they are where rigs.luau's DESCRIPTION_TURN and DESCRIPTION_PLACES come from. The
-- evidence is in the pivoted, placed, rescaled and Handle lines, which r-engine works out from them.
-- parity: physics=on
local Players = game:GetService("Players")
local function CF(C)
	return P.f32s(C:GetComponents())
end
local function Sorted(List)
	table.sort(List, function(A, B)
		return A.Name < B.Name
	end)
	return List
end
local function Parts(Model)
	local Found = {}
	for _, X in Model:GetChildren() do
		if X:IsA("BasePart") then
			table.insert(Found, X)
		end
	end
	return Sorted(Found)
end
local function ShowParts(Label, Model)
	print(Label, "pivot", CF(Model:GetPivot()))
	for _, X in Parts(Model) do
		print(Label, X.Name, CF(X.CFrame))
	end
end
local function Hat(HatName, AttachmentName)
	local Accessory = Instance.new("Accessory")
	Accessory.Name = HatName
	local Handle = Instance.new("Part")
	Handle.Name = "Handle"
	Handle.Size = Vector3.new(1, 0.5, 1.5)
	Handle.CFrame = CFrame.new(5, 5, 5)
	Handle.Parent = Accessory
	local A = Instance.new("Attachment")
	A.Name = AttachmentName
	A.CFrame = CFrame.new(0, -0.25, 0.125) * CFrame.Angles(math.rad(30), 0, 0)
	A.Parent = Handle
	return Accessory, Handle
end
local function ShowHandle(Label, Model, Handle)
	print(Label, "handle", CF(Handle.CFrame))
	local Rigid = Handle:FindFirstChildOfClass("RigidConstraint")
	local Weld = Model.Head:FindFirstChild("HeadWeld")
	if Rigid then
		local Own, Theirs = Rigid.Attachment0, Rigid.Attachment1
		print(Label, "part", Theirs.Parent.Name, CF(Theirs.Parent.CFrame))
		print(Label, "own", CF(Own.CFrame), "world", CF(Own.WorldCFrame))
		print(Label, "theirs", CF(Theirs.CFrame), "world", CF(Theirs.WorldCFrame))
		print(Label, "apart", CF(Theirs.WorldCFrame:ToObjectSpace(Own.WorldCFrame)))
	elseif Weld and Weld.Part1 == Handle then
		print(Label, "part", Weld.Part0.Name, CF(Weld.Part0.CFrame))
		print(Label, "c0", CF(Weld.C0), "c1", CF(Weld.C1))
		print(Label, "apart", CF(Weld.Part0.CFrame:ToObjectSpace(Handle.CFrame)))
	else
		print(Label, "not joined")
	end
end
local SCALED = { HeadScale = 1.5, HeightScale = 1.2, WidthScale = 0.8, DepthScale = 0.9, BodyTypeScale = 0.5, ProportionScale = 0.25 }
local function Rig(Scales)
	local Description = Instance.new("HumanoidDescription")
	for Key, Value in Scales do
		(Description :: any)[Key] = Value
	end
	return Players:CreateHumanoidModelFromDescriptionAsync(Description, Enum.HumanoidRigType.R15)
end

P.sync()
print("server " .. tostring(game:GetService("RunService"):IsServer()))
for _, Kind in { "R15", "R15-scaled" } do
	local Model = Rig(if Kind == "R15" then {} else SCALED)
	Model.Name = "Rig" .. Kind
	ShowParts(Kind .. " made", Model)
	local Joints = {}
	for _, X in Model:GetDescendants() do
		if X:IsA("AnimationConstraint") then
			table.insert(Joints, X)
		end
	end
	for _, Joint in Sorted(Joints) do
		print(Kind, "joint", Joint.Name, "in", Joint.Parent.Name, "a0", Joint.Attachment0.Parent.Name, CF(Joint.Attachment0.CFrame), "a1", Joint.Attachment1.Parent.Name, CF(Joint.Attachment1.CFrame), "transform", CF(Joint.Transform))
	end
	for _, X in Model:GetChildren() do
		if X:IsA("BasePart") then
			X.Anchored = true
		end
	end
	Model:PivotTo(CFrame.new(0, 20, 0))
	ShowParts(Kind .. " pivoted", Model)
	Model.Parent = workspace
	ShowParts(Kind .. " placed", Model)
	local Humanoid = Model:FindFirstChildOfClass("Humanoid")
	local Handles = {}
	for _, Entry in { { "Cap", "HatAttachment" }, { "Belt", "WaistBackAttachment" }, { "Glove", "RightGripAttachment" }, { "Odd", "NoSuchAttachment" } } do
		local Accessory, Handle = Hat(Entry[1], Entry[2])
		Humanoid:AddAccessory(Accessory)
		ShowHandle(`{Kind} {Entry[1]}`, Model, Handle)
		Handles[Entry[1]] = Handle
	end
	task.wait()
	Humanoid.BodyHeightScale.Value = 1.5
	task.wait()
	ShowParts(Kind .. " rescaled", Model)
	ShowHandle(Kind .. " rescaled Cap", Model, Handles.Cap)
	Model:Destroy()
end
do
	-- not anchored: everything is read before the first step
	local Model = Rig({})
	Model.Name = "Free"
	Model:PivotTo(CFrame.new(0, 20, 0))
	ShowParts("free pivoted", Model)
	Model.Parent = workspace
	ShowParts("free placed", Model)
	local Accessory, Handle = Hat("Cap", "HatAttachment")
	Model:FindFirstChildOfClass("Humanoid"):AddAccessory(Accessory)
	ShowHandle("free Cap", Model, Handle)
	Model:Destroy()
end
