-- Which of several MaterialVariants of one name and base material counts (GetMaterialVariant's answer), by the order they were made in
-- and the order they came into MaterialService: made 1 to 6 and parented in other orders; the one that counts taken out each time;
-- in Folders; cloned; given the name later. Each variant is named by its StudsPerTile.
-- members: MaterialService:GetMaterialVariant
local Service = game:GetService("MaterialService")
local function Made(Count)
	local List = {}
	for Index = 1, Count do
		local Variant = Instance.new("MaterialVariant")
		Variant.Name = "Twin"
		Variant.StudsPerTile = Index
		List[Index] = Variant
	end
	return List
end
local function Found()
	local Variant = Service:GetMaterialVariant(Enum.Material.Plastic, "Twin")
	return if Variant then tostring(Variant.StudsPerTile) else "nil"
end
local function Clear(List)
	for _, Variant in List do
		Variant:Destroy()
	end
end

for _, Order in { { 1, 2, 3, 4, 5, 6 }, { 6, 5, 4, 3, 2, 1 }, { 4, 1, 6, 2, 5, 3 }, { 3, 6, 1, 5, 2, 4 } } do
	local List, Out = Made(6), {}
	for _, Index in Order do
		List[Index].Parent = Service
		table.insert(Out, Found())
	end
	print("came in", table.concat(Order, " "), "counts", table.concat(Out, " "))
	task.wait()
	print("a frame later", Found())
	Out = {}
	for _ = 1, 6 do
		local Counts = Service:GetMaterialVariant(Enum.Material.Plastic, "Twin")
		table.insert(Out, tostring(Counts.StudsPerTile))
		Counts.Parent = nil
	end
	print("the one that counts taken out each time", table.concat(Out, " "), Found())
	Clear(List)
end

local List = Made(4)
local Early, Late = Instance.new("Folder"), Instance.new("Folder")
Early.Parent = Service
Late.Parent = Service
List[4].Parent = Early
List[2].Parent = Late
print("in two Folders", Found())
List[3].Parent = Service
List[1].Parent = Late
print("and beside them", Found())
Early.Parent = nil
print("the first Folder out", Found())
Early.Parent = Service
print("and back", Found())
Clear(List)

List = Made(2)
List[2].Parent = Service
local Copy = List[1]:Clone()
Copy.StudsPerTile = 9
Copy.Parent = Service
print("a clone made last", Found())
List[1].Parent = Service
print("and its original", Found())
Copy:Destroy()
print("the clone gone", Found())
Clear(List)

List = Made(3)
for _, Variant in List do
	Variant.Name = "Other"
	Variant.Parent = Service
end
local Out = {}
for _, Index in { 3, 1, 2 } do
	List[Index].Name = "Twin"
	table.insert(Out, Found())
end
print("named 3 1 2", table.concat(Out, " "))
Clear(List)
Early:Destroy()
Late:Destroy()
