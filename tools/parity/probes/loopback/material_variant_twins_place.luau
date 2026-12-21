-- parity: loopback project=material-twins
-- Which of three MaterialVariants of one name and base material a place saves counts (GetMaterialVariant's answer, each named by its
-- StudsPerTile: 1, 2 and 3 in the place's order, each in a Folder), on the server and on a client that joined it; then as the server takes the one that
-- counts there out and puts it back, and adds one.
local Service = game:GetService("MaterialService")
local function Print(Name)
	local Found = Service:GetMaterialVariant(Enum.Material.Brick, "Meadow")
	local Order = {}
	for _, Variant in Service:GetDescendants() do
		if Variant:IsA("MaterialVariant") then
			table.insert(Order, tostring(Variant.StudsPerTile))
		end
	end
	print(`{Name}: counts {if Found then Found.StudsPerTile else "nil"} of {table.concat(Order, " ")}`)
end
local function Wait()
	for _ = 1, 30 do
		task.wait()
	end
end

Print("from the place")
P.meet("placed")
--- server
local Counts = Service:GetMaterialVariant(Enum.Material.Brick, "Meadow")
local Home = Counts.Parent
Counts.Parent = nil
Wait()
P.meet("one out")
Print("the one that counts out")
P.meet("one out, read")
Counts.Parent = Home
Wait()
P.meet("one back")
Print("and back")
P.meet("one back, read")
local Copy = (Service :: any).A.Meadow:Clone()
Copy.StudsPerTile = 9
Copy.Parent = Service
Wait()
P.meet("a clone")
Print("a clone added")
--- client
P.meet("one out")
Wait()
Print("the one that counts out")
P.meet("one out, read")
P.meet("one back")
Wait()
Print("and back")
P.meet("one back, read")
P.meet("a clone")
Wait()
Print("a clone added")
