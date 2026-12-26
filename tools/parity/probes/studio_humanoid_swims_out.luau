-- A rig that swims lying flat and loses its water: the states it goes through until it stands, and whether it swims on when the water is
-- back a moment later. Its water is its own block, taken away and put back around it.
-- parity: physics=on
local Players = game:GetService("Players")
local Terrain = workspace.Terrain
local V = Vector3.new
local TOP = 120
-- (one of each made first: making one can take seconds)
local Made = {}
for _, Kind in { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 } do
	Made[Kind] = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Kind)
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
	local function Swims(Column, Depth, Way, Back)
		local Middle = V(Column * 100 - 300, TOP / 2 + 20, Row * 160 - 240)
		local Water, Size = CFrame.new(Middle), V(64, TOP - 40, 120)
		local Floor = Instance.new("Part")
		Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = true, V(64, 2, 140), V(Middle.X, 15, Middle.Z), workspace
		Terrain:FillBlock(Water, Size, Enum.Material.Water)
		local Model = Made[Kind]:Clone()
		local Humanoid, Root = Model:FindFirstChildOfClass("Humanoid"), Model:FindFirstChild("HumanoidRootPart")
		Model:PivotTo(CFrame.new(Middle.X, TOP - Depth, Middle.Z + 40))
		local States, Rose = {}, nil
		Humanoid.StateChanged:Connect(function(Old, New)
			table.insert(States, New.Name)
			if Old == Enum.HumanoidStateType.GettingUp then
				Rose = if Root.CFrame.UpVector.Y > 0.9 then "over 0.9" else "not over 0.9"
			end
		end)
		Model.Parent = workspace
		Humanoid:Move(Way)
		task.wait(3)
		local Up = Root.CFrame.UpVector.Y
		local First = `{Humanoid:GetState().Name}, {if Up < 0.7 then "flat" elseif Up > 0.9 then "upright" else "between"}`
		table.clear(States)
		Rose = nil
		Terrain:FillBlock(Water, Size + V(8, 8, 8), Enum.Material.Air)
		if Back then
			task.wait(Back)
			Terrain:FillBlock(Water, Size, Enum.Material.Water)
		else
			Humanoid:Move(V(0, 0, 0))
		end
		-- until it runs on the floor, or swims again
		local Until, Last = os.clock() + 20, if Back then "Swimming" else "Landed > Running"
		while not table.concat(States, " > "):find(Last, 1, true) and os.clock() < Until do
			task.wait()
		end
		return `{First}, then {table.concat(States, " > ")}, up as it stopped getting up {Rose}`
	end
	local Name = Kind.Name
	Case(`{Name} forward at the surface`, function()
		return Swims(1, 3, V(0, 0, -1))
	end)
	Case(`{Name} forward below it`, function()
		return Swims(2, 30, V(0, 0, -1))
	end)
	Case(`{Name} still below it`, function()
		return Swims(3, 30, V(0, 0, 0))
	end)
	Case(`{Name} forward at the surface, the water back after 0.2 s`, function()
		return Swims(4, 3, V(0, 0, -1), 0.2)
	end)
	Case(`{Name} forward below it, the water back after 0.2 s`, function()
		return Swims(5, 30, V(0, 0, -1), 0.2)
	end)
end
local Deadline = os.clock() + 60
while Ended < Order and os.clock() < Deadline do
	task.wait()
end
for _, Line in Results do
	print(Line)
end
