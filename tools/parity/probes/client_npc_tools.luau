-- Tools given to models a script makes itself, R15 and R6: by EquipTool, a Parent write, inside the model as it comes into the
-- Workspace, inside a clone, from the Workspace, with a Handle that RequiresHandle does not ask for, and with none. A server equips
-- each of them and grips those with a Handle; a client equips none, and its EquipTool leaves a tool that lies in the Workspace
-- where it is
-- members: Tool.Equipped, Tool.Unequipped, Tool.RequiresHandle, Humanoid:EquipTool, Humanoid:UnequipTools
local Run = game:GetService("RunService")
local function Frames(N) for _ = 1, N do Run.Heartbeat:Wait() end end
local function Rig(Type)
	local Model = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Type)
	Model.Name = "Npc"
	Model.HumanoidRootPart.Anchored = true
	Model:PivotTo(CFrame.new(0, 300, 0))
	return Model
end
local function Hear(Tool, Log)
	Tool.Equipped:Connect(function(Mouse) table.insert(Log, "Equipped " .. typeof(Mouse)) end)
	Tool.Unequipped:Connect(function() table.insert(Log, "Unequipped") end)
end
local function Sword()
	local Tool, Handle = Instance.new("Tool"), Instance.new("Part")
	Tool.Name = "Sword"
	Handle.Name, Handle.Size, Handle.CanCollide, Handle.Anchored = "Handle", Vector3.new(0.3, 3, 0.3), false, true
	Handle.Parent = Tool
	return Tool
end
local function Grips(Model)
	local Arm, Found = Model:FindFirstChild("RightHand") or Model["Right Arm"], {}
	for _, X in Arm:GetChildren() do
		if X.Name == "RightGrip" then table.insert(Found, X.ClassName .. " " .. tostring(X.Part1)) end
	end
	return if #Found == 0 then "none" else table.concat(Found, ", ")
end
for _, Type in { Enum.HumanoidRigType.R15, Enum.HumanoidRigType.R6 } do
	for _, How in { "EquipTool", "Parent", "inside", "a clone", "from the Workspace", "handle not required", "without a handle" } do
		local Model, Tool, Log = Rig(Type), Sword(), {}
		if How == "handle not required" or How == "without a handle" then Tool.RequiresHandle = false end
		if How == "without a handle" then Tool.Handle:Destroy() end
		if How == "inside" or How == "a clone" then
			Tool.Parent = Model
			if How == "a clone" then
				local Copy = Model:Clone()
				Model:Destroy()
				Model, Tool = Copy, Copy.Sword
			end
			Hear(Tool, Log)
			Model.Parent = workspace
		else
			Hear(Tool, Log)
			Model.Parent = workspace
			Frames(2)
			if How == "from the Workspace" then Tool.Parent = workspace end
			if How == "EquipTool" or How == "from the Workspace" then Model.Humanoid:EquipTool(Tool) else Tool.Parent = Model end
		end
		local Now = Grips(Model)
		Frames(3)
		print(`{Type.Name} {How} | grip {Now}, later {Grips(Model)} | in {Tool.Parent} | {table.concat(Log, ", ")}`)
		table.clear(Log)
		Model.Humanoid:UnequipTools()
		Frames(2)
		print(`{Type.Name} {How} unequipped | grip {Grips(Model)} | in {Tool.Parent} | {table.concat(Log, ", ")}`)
		Tool:Destroy()
		Model:Destroy()
	end
end
