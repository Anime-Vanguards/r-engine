-- Humanoid:ApplyDescription(Async/Reset) and GetAppliedDescription with descriptions that name no asset (services.luau,
-- "Characters" in docs/engine.md): who may call them, what a Humanoid outside a character or the DataModel answers, whether the
-- call yields, and what an applied description changes on R15 and R6 rigs: the scale values (the same instances or new ones),
-- HipHeight, each body part's size and colour, Body Colors, the description kept under the Humanoid, and what
-- GetAppliedDescription returns (a copy or the kept one, its values).
-- parity: physics=on
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local function V(X)
	return P.f32s(X.X, X.Y, X.Z)
end
local function C3(C)
	return P.f32s(C.R, C.G, C.B)
end
local FIELDS = { "HeightScale", "WidthScale", "DepthScale", "HeadScale", "BodyTypeScale", "ProportionScale" }
local COLOURS = { "HeadColor", "TorsoColor", "LeftArmColor", "RightArmColor", "LeftLegColor", "RightLegColor" }
local function DescriptionText(D)
	local Parts = {}
	for _, Field in FIELDS do
		table.insert(Parts, Field .. "=" .. P.f32(D[Field]))
	end
	for _, Field in COLOURS do
		table.insert(Parts, Field .. "=" .. C3(D[Field]))
	end
	return table.concat(Parts, " ")
end
local function Described(Values)
	local D = Instance.new("HumanoidDescription")
	for Key, Value in Values do
		D[Key] = Value
	end
	return D
end
local function NewRig(Kind)
	local Model = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType[Kind])
	Model.Name = "Rig" .. Kind
	Model:PivotTo(CFrame.new(0, 50, 0))
	for _, X in Model:GetChildren() do
		if X:IsA("BasePart") then
			X.Anchored = true
		end
	end
	return Model, Model:FindFirstChildOfClass("Humanoid")
end
local Seen = {}
local function Id(X)
	if not X then
		return "nil"
	end
	if not Seen[X] then
		table.insert(Seen, X)
		Seen[X] = #Seen
	end
	return "#" .. Seen[X]
end
local function Show(Label, Model, Humanoid)
	local Values = {}
	for _, X in Humanoid:GetChildren() do
		if X:IsA("ValueBase") then
			table.insert(Values, X.Name .. "=" .. Id(X) .. ":" .. P.f32(X.Value))
		end
	end
	print(Label .. " values " .. table.concat(Values, " "))
	print(Label .. " hip " .. P.f32(Humanoid.HipHeight) .. " auto " .. tostring(Humanoid.AutomaticScalingEnabled))
	local Kept = {}
	for _, X in Humanoid:GetChildren() do
		if X:IsA("HumanoidDescription") then
			table.insert(Kept, X)
		end
	end
	print(Label .. " kept " .. #Kept)
	for _, X in Kept do
		print(Label .. " kept " .. Id(X) .. " " .. X.Name .. " " .. DescriptionText(X))
	end
	local Ok, Applied = pcall(Humanoid.GetAppliedDescription, Humanoid)
	if Ok then
		print(Label .. " applied " .. Id(Applied) .. " " .. Applied.ClassName .. " " .. Applied.Name .. " in " .. (if Applied.Parent then Applied.Parent:GetFullName() else "nil") .. " " .. DescriptionText(Applied))
	else
		print(Label .. " applied error " .. P.err(Applied))
	end
	for _, X in Model:GetChildren() do
		if X:IsA("BodyColors") then
			print(Label .. " colors " .. Id(X) .. " " .. X.Name .. " " .. C3(X.HeadColor3) .. " / " .. C3(X.TorsoColor3) .. " / " .. C3(X.LeftArmColor3) .. " / " .. C3(X.RightArmColor3) .. " / " .. C3(X.LeftLegColor3) .. " / " .. C3(X.RightLegColor3))
		end
	end
	-- (by name: ApplyDescriptionReset builds every body part again, which a running engine then lists last)
	local Parts = {}
	for _, X in Model:GetChildren() do
		if X:IsA("BasePart") then
			table.insert(Parts, X)
		end
	end
	table.sort(Parts, function(A, B)
		return A.Name < B.Name
	end)
	for _, X in Parts do
		do
			local Line = { Label, "part", X.Name, V(X.Size), C3(X.Color) }
			for _, A in X:GetChildren() do
				if A:IsA("Attachment") and (A.Name == "HatAttachment" or A.Name == "NeckRigAttachment" or A.Name == "RightHipRigAttachment" or A.Name == "RootRigAttachment") then
					table.insert(Line, A.Name .. "=" .. V(A.Position))
				end
			end
			print(table.concat(Line, " "))
		end
	end
end
local function Apply(Label, Humanoid, Method, Description)
	local Frames = P.frames()
	local Changes = {}
	local Model = Humanoid.Parent
	local Added, Removed
	if Model then
		Added = Model.DescendantAdded:Connect(function(X)
			table.insert(Changes, "+" .. X.ClassName .. ":" .. X.Name)
		end)
		Removed = Model.DescendantRemoving:Connect(function(X)
			table.insert(Changes, "-" .. X.ClassName .. ":" .. X.Name)
		end)
	end
	local Result = P.try(Humanoid[Method], Humanoid, Description)
	print(Label .. " " .. Method .. " " .. Result .. " frames " .. Frames())
	task.wait()
	if Added then
		Added:Disconnect()
		Removed:Disconnect()
		print(Label .. " changes " .. table.concat(Changes, " "))
	end
	if typeof(Description) == "Instance" then
		print(Label .. " given in " .. (if Description.Parent then Description.Parent:GetFullName() else "nil"))
	end
end

P.sync()
print("server " .. tostring(RunService:IsServer()))
do
	local Humanoid = Instance.new("Humanoid")
	local Ok, Applied = pcall(Humanoid.GetAppliedDescription, Humanoid)
	print("loose applied " .. (if Ok then Applied.ClassName .. " " .. Applied.Name .. " " .. tostring(Applied.Parent) .. " " .. DescriptionText(Applied) else "error " .. P.err(Applied)))
	print("loose again same " .. tostring(Ok and Humanoid:GetAppliedDescription() == Applied))
	Apply("loose", Humanoid, "ApplyDescription", Described({ HeightScale = 1.2 }))
	print("loose args nil " .. P.try(Humanoid.ApplyDescription, Humanoid, nil))
	print("loose args folder " .. P.try(Humanoid.ApplyDescription, Humanoid, Instance.new("Folder")))
end
do
	local Model, Humanoid = NewRig("R15")
	Show("r15 start", Model, Humanoid)
	print("r15 start same " .. tostring(Humanoid:GetAppliedDescription() == Humanoid:GetAppliedDescription()))
	Apply("r15 unplaced", Humanoid, "ApplyDescription", Described({ HeightScale = 1.2 }))
	Show("r15 unplaced", Model, Humanoid)
	Model.Parent = workspace
	local Given = Described({ HeightScale = 1.2, WidthScale = 0.8, DepthScale = 0.9, HeadScale = 1.1, BodyTypeScale = 0.5, ProportionScale = 0.25, HeadColor = Color3.new(1, 0, 0), TorsoColor = Color3.fromRGB(10, 200, 30), LeftArmColor = Color3.new(0, 0, 1), RightArmColor = Color3.new(1, 1, 0), LeftLegColor = Color3.new(0, 1, 1), RightLegColor = Color3.new(1, 0, 1) })
	Given.Name = "Mine"
	Apply("r15 placed", Humanoid, "ApplyDescription", Given)
	Show("r15 placed", Model, Humanoid)
	print("r15 placed applied is given " .. tostring(Humanoid:GetAppliedDescription() == Given))
	local Copy = Humanoid:GetAppliedDescription()
	Copy.HeightScale = 2
	print("r15 copy written kept " .. P.f32(Humanoid:GetAppliedDescription().HeightScale))
	Apply("r15 default", Humanoid, "ApplyDescription", Instance.new("HumanoidDescription"))
	Show("r15 default", Model, Humanoid)
	Apply("r15 async", Humanoid, "ApplyDescriptionAsync", Described({ HeightScale = 0.9, HeadScale = 1.25, HeadColor = Color3.new(0.5, 0.25, 0.75) }))
	Show("r15 async", Model, Humanoid)
	Apply("r15 reset", Humanoid, "ApplyDescriptionReset", Described({ WidthScale = 0.7 }))
	Show("r15 reset", Model, Humanoid)
	print("r15 nil " .. P.try(Humanoid.ApplyDescription, Humanoid, nil))
	print("r15 folder " .. P.try(Humanoid.ApplyDescription, Humanoid, Instance.new("Folder")))
	Humanoid.AutomaticScalingEnabled = false
	Apply("r15 manual", Humanoid, "ApplyDescription", Described({ HeightScale = 1.3 }))
	Show("r15 manual", Model, Humanoid)
	Model:Destroy()
end
do
	local Model, Humanoid = NewRig("R15")
	Model.Parent = workspace
	Humanoid.BodyHeightScale.Value = 1.1
	task.wait()
	Show("r15 written", Model, Humanoid)
	Model["Body Colors"]:Destroy()
	Humanoid.HumanoidDescription:Destroy()
	Humanoid.BodyWidthScale:Destroy()
	Show("r15 stripped", Model, Humanoid)
	Apply("r15 stripped", Humanoid, "ApplyDescription", Described({ WidthScale = 1.1, TorsoColor = Color3.new(0.25, 0.5, 0.75) }))
	Show("r15 restored", Model, Humanoid)
	Model:Destroy()
end
do
	local Model, Humanoid = NewRig("R6")
	Model.Parent = workspace
	Show("r6 start", Model, Humanoid)
	Apply("r6 placed", Humanoid, "ApplyDescription", Described({ HeightScale = 1.2, HeadColor = Color3.new(1, 0, 0), LeftLegColor = Color3.new(0, 1, 1) }))
	Show("r6 placed", Model, Humanoid)
	Model:Destroy()
end
do
	local Model = Instance.new("Model")
	Model.Name = "Plain"
	local Head = Instance.new("Part")
	Head.Name = "Head"
	Head.Anchored = true
	Head.Parent = Model
	local Humanoid = Instance.new("Humanoid")
	Humanoid.Parent = Model
	Model.Parent = workspace
	Show("plain start", Model, Humanoid)
	Apply("plain", Humanoid, "ApplyDescription", Described({ HeightScale = 1.2, HeadColor = Color3.new(1, 0, 0) }))
	Show("plain", Model, Humanoid)
	Model:Destroy()
end
