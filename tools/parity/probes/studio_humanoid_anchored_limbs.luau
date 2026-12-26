-- Which parts of a rig collide when its root was anchored before it came into the Workspace: such a Humanoid falls at its first step
-- (humanoid_states.luau, "birth anchored") and, held, neither lies nor gets up. Beside one that is anchored once it stands and
-- one that is anchored tilted. Each line: its state and what collides after a second, then after seven more.
-- parity: physics=on
local Players = game:GetService("Players")
-- (one of each made first: making one can take seconds)
local Made = {}
for _, Kind in { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 } do
	Made[Kind] = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Kind)
end
local function Rig(Kind, Place)
	local Model = Made[Kind]:Clone()
	Model:PivotTo(Place)
	return Model, Model:FindFirstChildOfClass("Humanoid"), Model:FindFirstChild("HumanoidRootPart")
end
local function Collides(Model)
	local Count = { Torso = 0, Limbs = 0, Head = 0, Root = 0 }
	local All = { Torso = 0, Limbs = 0, Head = 0, Root = 0 }
	for _, Part in Model:GetChildren() do
		if Part:IsA("BasePart") then
			local Of = if Part.Name == "Head" then "Head" elseif Part.Name == "HumanoidRootPart" then "Root" elseif Part.Name:find("Torso") then "Torso" else "Limbs"
			All[Of] += 1
			Count[Of] += if Part.CanCollide then 1 else 0
		end
	end
	local Out = {}
	for _, Of in { "Torso", "Limbs", "Head", "Root" } do
		table.insert(Out, `{Of:lower()} {if Count[Of] == 0 then "off" elseif Count[Of] == All[Of] then "on" else `{Count[Of]} of {All[Of]}`}`)
	end
	return table.concat(Out, ", ")
end
local Order, Ended, Results = 0, 0, {}
local function Case(Label, Work)
	Order += 1
	local At = Order
	Results[At] = Label .. ": did not end"
	task.spawn(function()
		local Good, Text = pcall(Work)
		Results[At] = Label .. ": " .. (if Good then Text else "error " .. P.err(Text))
		Ended += 1
	end)
end
for Row, Kind in { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 } do
	local function Stands(Column, Anchored, Turn, Later)
		local Place = CFrame.new(Column * 30, 100, Row * 30)
		local Floor = Instance.new("Part")
		Floor.Anchored, Floor.Size, Floor.CFrame, Floor.Parent = true, Vector3.new(20, 1, 20), Place - Vector3.new(0, 3.5, 0), workspace
		local Model, Humanoid, Root = Rig(Kind, Place * Turn)
		Root.Anchored = Anchored
		local States = {}
		Humanoid.StateChanged:Connect(function(_, New)
			table.insert(States, New.Name)
		end)
		Model.Parent = workspace
		local Out = {}
		local function Say()
			table.insert(Out, `{Humanoid:GetState().Name}, {Collides(Model)}`)
		end
		task.wait(1)
		Say()
		if Later then
			Later(Root)
		end
		task.wait(7)
		Say()
		return `{table.concat(Out, " | ")} ({table.concat(States, " > ")})`
	end
	local Name = Kind.Name
	Case(`{Name} free`, function()
		return Stands(1, false, CFrame.identity)
	end)
	Case(`{Name} anchored since it was made`, function()
		return Stands(2, true, CFrame.identity)
	end)
	Case(`{Name} anchored since it was made, tilted`, function()
		return Stands(3, true, CFrame.Angles(math.rad(80), 0, 0))
	end)
	Case(`{Name} anchored once it stands`, function()
		return Stands(4, false, CFrame.identity, function(Root)
			Root.Anchored = true
		end)
	end)
end
local Deadline = os.clock() + 60
while Ended < Order and os.clock() < Deadline do
	task.wait()
end
for _, Line in Results do
	print(Line)
end
