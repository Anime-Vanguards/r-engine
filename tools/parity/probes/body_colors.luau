-- What a BodyColors writes to a character's body parts, and when: read right after each step, and again two Heartbeats on where that
-- changes something. Colours: the BodyColors' red or blue, the parts painted green between the cases
-- members: BodyColors.HeadColor3, BodyColors.TorsoColor3, BodyColors.LeftArmColor, BodyColors.TorsoColor, BasePart.Color
-- members: Humanoid.RigType, Instance:Clone, Instance.Parent
local Players, Run, RS = game:GetService("Players"), game:GetService("RunService"), game:GetService("ReplicatedStorage")
local RED, GREEN, BLUE, YELLOW = Color3.fromRGB(230, 20, 20), Color3.fromRGB(20, 200, 20), Color3.fromRGB(20, 20, 230), Color3.fromRGB(230, 230, 20)
local NAMES = { "HeadColor3", "TorsoColor3", "LeftArmColor3", "RightArmColor3", "LeftLegColor3", "RightLegColor3" }
local KNOWN = { ["230,20,20"] = "red", ["20,200,20"] = "green", ["20,20,230"] = "blue", ["230,230,20"] = "yellow" }
local function Named(C)
	local Key = `{math.round(C.R * 255)},{math.round(C.G * 255)},{math.round(C.B * 255)}`
	return KNOWN[Key] or Key
end
local function See(Model)
	local List = {}
	for _, Part in Model:GetChildren() do
		if Part:IsA("BasePart") then
			table.insert(List, `{Part.Name} {Named(Part.Color)}`)
		end
	end
	return table.concat(List, ", ")
end
local function Beats(Count)
	for _ = 1, Count do
		Run.Heartbeat:Wait()
	end
end
local function Part(Name, Class)
	local New = Instance.new(Class or "Part")
	New.Name, New.Anchored, New.Color, New.Position = Name, true, GREEN, Vector3.new(0, 600, 0)
	return New
end
local function Colours(Color)
	local New = Instance.new("BodyColors")
	for _, Name in NAMES do
		(New :: any)[Name] = Color
	end
	return New
end
local function Paint(Model)
	for _, Child in Model:GetChildren() do
		if Child:IsA("BasePart") then
			Child.Color = GREEN
		end
	end
end
for _, Kind in { "R6", "R15" } do
	local List = if Kind == "R6" then { "Head", "Torso", "Left Arm", "Right Leg", "HumanoidRootPart", "Extra" } else { "Head", "UpperTorso", "LowerTorso", "LeftUpperArm", "LeftHand", "RightFoot", "HumanoidRootPart", "Extra" }
	local Arm = if Kind == "R6" then "Left Arm" else "LeftUpperArm"
	local function Person()
		local New = Instance.new("Humanoid")
		New.RigType = (Enum.HumanoidRigType :: any)[Kind]
		return New
	end
	local function Make(Parent, Class, Alone)
		local Model = Instance.new(Class or "Model")
		for _, Name in List do
			Part(Name).Parent = Model
		end
		if not Alone then
			Person().Parent = Model
		end
		Model.Parent = Parent
		return Model
	end
	local function Tell(Label, Model)
		local Now = See(Model)
		Beats(2)
		local Later = See(Model)
		print(`{Kind} {Label} | {Now}{if Later ~= Now then " | later " .. Later else ""}`)
	end
	-- writes, in the Workspace
	local Model = Make(workspace)
	local Body = Colours(RED)
	Body.Parent = Model
	Tell("added to a placed character", Model)
	Body.TorsoColor3 = BLUE
	Tell("TorsoColor3 blue", Model)
	Body.LeftArmColor = BrickColor.new("Bright yellow")
	Tell("LeftArmColor Bright yellow", Model)
	Paint(Model)
	Body.TorsoColor3 = BLUE
	Tell("parts green, the TorsoColor3 it has", Model)
	Body.HeadColor3 = BLUE
	Tell("HeadColor3 blue", Model)
	Paint(Model)
	Body.Name = "Other"
	Model.Parent = nil
	Model.Parent = workspace
	Tell("parts green, renamed, the model out and in", Model)
	local Copy = Model:Clone()
	Tell("its clone", Copy)
	Copy.Parent = workspace
	Tell("its clone placed", Copy)
	Copy:Destroy()
	-- an afterimage: a clone's body parts written before it is placed
	Copy = Model:Clone()
	for _, Child in Copy:GetChildren() do
		if Child:IsA("BasePart") then
			Child.Color, Child.Material, Child.Transparency = GREEN, Enum.Material.Neon, 0.5
		end
	end
	Tell("a clone written green", Copy)
	local Writes = 0
	for _, Child in Copy:GetChildren() do
		if Child:IsA("BasePart") then
			Child:GetPropertyChangedSignal("Color"):Connect(function()
				Writes += 1
			end)
		end
	end
	Copy.Parent = workspace
	Tell("a clone written green, then placed", Copy)
	print(`{Kind} its parts' Color events | {Writes}`)
	Copy:FindFirstChildOfClass("BodyColors").TorsoColor3 = RED
	Tell("its TorsoColor3 red", Copy)
	Copy:Destroy()
	Model:FindFirstChild(Arm):Destroy()
	Part(Arm).Parent = Model
	Tell("a limb that comes later", Model)
	Model:FindFirstChildOfClass("Humanoid"):Destroy()
	Body.TorsoColor3 = RED
	Tell("TorsoColor3 red without the Humanoid", Model)
	Person().Parent = Model
	Tell("a Humanoid that comes", Model)
	Model:Destroy()
	-- out of the Workspace, in ReplicatedStorage
	for _, Where in { false, RS } do
		local Held = Make(Where or nil)
		local Label = if Where then "in ReplicatedStorage" else "in nil"
		local New = Colours(RED)
		New.Parent = Held
		Tell(`added {Label}`, Held)
		New.HeadColor3 = BLUE
		Tell(`HeadColor3 blue {Label}`, Held)
		Held:Destroy()
	end
	-- no Humanoid, no Model, deeper, two of them
	Model = Make(workspace, "Model", true)
	Colours(RED).Parent = Model
	Tell("no Humanoid", Model)
	Model:Destroy()
	Model = Make(workspace, "Folder")
	Colours(RED).Parent = Model
	Tell("in a Folder", Model)
	Model:Destroy()
	Model = Make(workspace)
	local Inner = Instance.new("Model")
	Part("Head").Parent = Inner
	Inner.Parent = Model
	local First, Second = Colours(RED), Colours(BLUE)
	First.Parent = Model
	Tell("one Model down", Inner)
	Second.Parent = Model
	Tell("a second BodyColors", Model)
	First.TorsoColor3 = GREEN
	Tell("the first's TorsoColor3 green", Model)
	Model:Destroy()
	-- a body part's names, twice, and the other rig's
	Model = Instance.new("Model")
	for _, Name in { "Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg", "UpperTorso", "LowerTorso", "LeftUpperArm", "LeftLowerArm", "LeftHand", "RightUpperArm", "RightLowerArm", "RightHand", "LeftUpperLeg", "LeftLowerLeg", "LeftFoot", "RightUpperLeg", "RightLowerLeg", "RightFoot", "HumanoidRootPart", "Handle", "Head" } do
		Part(Name).Parent = Model
	end
	Part("Torso", "WedgePart").Parent = Model
	Part("UpperTorso", "MeshPart").Parent = Model
	Person().Parent = Model
	Body = Colours(RED)
	Body.Parent = Model
	Tell("names", Model)
	Paint(Model)
	Model:FindFirstChildOfClass("Humanoid").RigType = if Kind == "R6" then Enum.HumanoidRigType.R15 else Enum.HumanoidRigType.R6
	Tell("parts green, the other RigType", Model)
	Body.HeadColor3 = BLUE
	Tell("then HeadColor3 blue", Model)
	Model = Instance.new("Model")
	Instance.new("Folder", Model).Name = "Head"
	Part("Head").Parent = Model
	Part(Arm).Parent = Model
	Person().Parent = Model
	Colours(RED).Parent = Model
	Tell("a Folder named Head first", Model)
	-- leaving: parts green first
	local function Fresh(Parent)
		local New, Its = Make(Parent), Colours(RED)
		Its.Parent = New
		Paint(New)
		return New, Its
	end
	Model, Body = Fresh(nil)
	Body.Parent = nil
	Tell("out of a model in nil", Model)
	Model, Body = Fresh(workspace)
	Body:Destroy()
	Tell("destroyed", Model)
	Model:Destroy()
	Model, Body = Fresh(workspace)
	local Other = Fresh(nil)
	Body.Parent = Other
	Tell("moved to another", Model)
	Tell("the other", Other)
	Model:Destroy()
	Model, Body = Fresh(workspace)
	Model:FindFirstChildOfClass("Humanoid").Parent = nil
	Body.Parent = nil
	Tell("out after the Humanoid", Model)
	Model:Destroy()
	Model, Body = Fresh(workspace)
	local Parts = Model:GetChildren()
	Model:Destroy()
	print(`{Kind} the model destroyed | {Parts[1].Name} {Named(Parts[1].Color)}, {Parts[2].Name} {Named(Parts[2].Color)}`)
	-- the order of the children
	for _, Order in { "head arm humanoid colours", "head arm colours humanoid", "head humanoid colours arm", "colours humanoid head arm", "humanoid head colours arm" } do
		Model = Instance.new("Model")
		for _, Name in string.split(Order, " ") do
			local New = if Name == "head" then Part("Head") elseif Name == "arm" then Part(Arm) elseif Name == "humanoid" then Person() else Colours(RED)
			New.Parent = Model
		end
		local Built = See(Model)
		Paint(Model)
		print(`{Kind} {Order} | built {Built} | parts green, cloned {See(Model:Clone())}`)
	end
	-- a description's rig
	local Description = Instance.new("HumanoidDescription")
	Description.TorsoColor, Description.HeadColor, Description.LeftArmColor, Description.RightLegColor = GREEN, GREEN, GREEN, GREEN
	Model = Players:CreateHumanoidModelFromDescription(Description, (Enum.HumanoidRigType :: any)[Kind])
	Model.HumanoidRootPart.Anchored = true
	Model:PivotTo(CFrame.new(0, 600, 0))
	Model.Parent = workspace
	local function Few()
		return `{Named(Model.Head.Color)} {Named(Model:FindFirstChild(if Kind == "R6" then "Torso" else "UpperTorso").Color)}`
	end
	print(`{Kind} a description's rig | {Few()}`)
	Model:FindFirstChildOfClass("BodyColors").TorsoColor3 = BLUE
	print(`{Kind} its TorsoColor3 blue | {Few()}`)
	Model.Head.Color = RED
	Model.Humanoid:ApplyDescription(Description)
	print(`{Kind} its description applied | {Few()}`)
	Model:Destroy()
	-- events
	Model = Make(workspace)
	Body = Colours(RED)
	Body.Parent = Model
	Beats(2)
	local Log = {}
	local Torso, Head = Model:FindFirstChild("Torso") or Model:FindFirstChild("UpperTorso"), Model:FindFirstChild("Head")
	for Name, Object in { torso = Torso, head = Head, colours = Body } do
		Object.Changed:Connect(function(Property)
			table.insert(Log, `{Name} {Property}`)
		end)
	end
	Body.TorsoColor3 = GREEN
	Beats(2)
	print(`{Kind} events of TorsoColor3 | {table.concat(Log, ", ")}`)
	table.clear(Log)
	Body.TorsoColor = BrickColor.new("Bright blue")
	Beats(2)
	print(`{Kind} events of TorsoColor | {table.concat(Log, ", ")} | {Named(Torso.Color)}`)
	table.clear(Log)
	Head.Color = GREEN
	Body.TorsoColor3 = RED
	Beats(2)
	print(`{Kind} events of Color, then TorsoColor3 | {table.concat(Log, ", ")}`)
	Model:Destroy()
	-- the order the parts are written in, whatever their own
	for _, From in { "first", "last" } do
		local Order = if Kind == "R6" then { "Head", "Torso", "Left Arm", "Right Arm", "Left Leg", "Right Leg" } else { "Head", "UpperTorso", "LowerTorso", "LeftUpperArm", "LeftLowerArm", "LeftHand", "RightUpperArm", "RightLowerArm", "RightHand", "LeftUpperLeg", "LeftLowerLeg", "LeftFoot", "RightUpperLeg", "RightLowerLeg", "RightFoot" }
		Model = Instance.new("Model")
		local Written = {}
		for Index = 1, #Order do
			local New = Part(Order[if From == "first" then Index else #Order + 1 - Index])
			New:GetPropertyChangedSignal("Color"):Connect(function()
				table.insert(Written, New.Name)
			end)
			New.Parent = Model
		end
		Person().Parent = Model
		Colours(RED).Parent = Model
		Beats(2)
		print(`{Kind} parts written, the Head {From} | {table.concat(Written, ", ")}`)
	end
	-- a limb's Color written in the step the BodyColors comes in, or one of its colours changes: on a character placed two Heartbeats
	-- before, and on one that is made in that step and placed at its end
	for _, Placed in { true, false } do
		for _, Order in {
			"Color, BodyColors in", "BodyColors in, Color", "BodyColors in, Color, its other colour", "BodyColors in, Color, the colour it has",
			"BodyColors in, its colour, Color", "Color, BodyColors in, its colour", "BodyColors in, Color, its colour", "Color, its colour, BodyColors in",
		} do
			local Held = Make(if Placed then workspace else nil)
			if Placed then
				Beats(2)
			end
			local Limb = Held:FindFirstChild("Torso") or Held:FindFirstChild("UpperTorso")
			local Fired, Its = 0, Colours(RED)
			Limb:GetPropertyChangedSignal("Color"):Connect(function()
				Fired += 1
			end)
			for _, What in string.split(Order, ", ") do
				if What == "Color" then
					Limb.Color = BLUE
				elseif What == "BodyColors in" then
					Its.Parent = Held
				elseif What == "its colour" then
					Its.TorsoColor3 = YELLOW
				elseif What == "its other colour" then
					Its.HeadColor3 = YELLOW
				else
					Its.TorsoColor3 = RED
				end
			end
			if not Placed then
				Held.Parent = workspace
			end
			Tell(`one step{if Placed then "" else ", then placed"}: {Order}`, Held)
			print(`{Kind} its {Limb.Name}'s Color events | {Fired}`)
			Held:Destroy()
		end
	end
end
