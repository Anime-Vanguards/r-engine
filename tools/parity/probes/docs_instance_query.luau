-- Instance:QueryDescendants as Roblox's reference states it (expected/docs_instance_query.txt names the page): the selectors
-- (ClassName by IsA, .Tag, #Name, [property = value], [$attribute], [$attribute = value]), combined selectors, the
-- combinators (>, >> as the default, the comma list) and the :not and :has pseudo-classes, on a small tree, with an empty
-- array when nothing matches (the result is not ordered: names are sorted here)
-- members: Instance:QueryDescendants
local function Make(ClassName, Name, Parent, Tags, Attributes)
	local Object = Instance.new(ClassName)
	Object.Name = Name
	for _, Tag in Tags or {} do
		Object:AddTag(Tag)
	end
	for Key, Value in Attributes or {} do
		Object:SetAttribute(Key, Value)
	end
	Object.Parent = Parent
	return Object
end

-- World
--   Tree1 (Model, .Apple, Variety=Fuji, Flavor=4)
--     Trunk (Part, .SwordPart, CanCollide false)
--     Red (SpotLight, .Red)
--   Tree2 (Model, .Apple, Variety=Gala)
--     Leaf (Part, OnFire=true)
--   RedTree (Part, FuelCapacity=75)
--   Rock (Part, FuelCapacity=50)
--   Bag (Folder)
--     Glow (PointLight)
local World = Make("Folder", "World", nil)
local Tree1 = Make("Model", "Tree1", World, { "Apple" }, { Variety = "Fuji", Flavor = 4 })
local Trunk = Make("Part", "Trunk", Tree1, { "SwordPart" })
Make("SpotLight", "Red", Tree1, { "Red" })
local Tree2 = Make("Model", "Tree2", World, { "Apple" }, { Variety = "Gala" })
local Leaf = Make("Part", "Leaf", Tree2, nil, { OnFire = true })
local RedTree = Make("Part", "RedTree", World, nil, { FuelCapacity = 75 })
local Rock = Make("Part", "Rock", World, nil, { FuelCapacity = 50 })
local Bag = Make("Folder", "Bag", World)
Make("PointLight", "Glow", Bag)
for _, Part in { Leaf, RedTree, Rock } do
	Part.CanCollide = true
end
Trunk.CanCollide = false

local function Query(Label, Selector)
	local Ok, Result = pcall(function()
		return World:QueryDescendants(Selector)
	end)
	if not Ok then
		print("query-" .. Label .. " error")
		return
	end
	local Names = {}
	for _, Object in Result do
		table.insert(Names, Object.Name)
	end
	table.sort(Names)
	print("query-" .. Label .. " " .. type(Result) .. " " .. #Result .. (if #Names > 0 then " " .. table.concat(Names, ",") else ""))
end

-- "ClassName - Matches instances of the specified class in a IsA relationship"
Query("class", "Part")
Query("class-isa", "BasePart")
Query("class-model", "Model")
-- ".Tag", "#Name"
Query("tag", ".Apple")
Query("name", "#RedTree")
-- "[property = value]"
Query("property", "[CanCollide = false]")
-- "[$attribute]" and "[$attribute = value]"
Query("attribute-set", "[$FuelCapacity]")
Query("attribute-value", "[$FuelCapacity = 75]")
-- the page's combined example: a Model tagged Apple with Variety Fuji and Flavor 4
Query("combined", "Model.Apple[$Variety = Fuji][$Flavor = 4]")
-- ">" direct children of the previous matches; a leading ">" from the instance itself
Query("child-combinator", "Model > .SwordPart")
Query("direct-children", "> Part")
-- ">>" descendants; the default first filter: "SpotLight.Red is the same as >> SpotLight.Red"
Query("descendant-combinator", "Model >> [$OnFire = true]")
Query("default-first", "SpotLight.Red")
Query("explicit-first", ">> SpotLight.Red")
-- "," a list of independent selectors
Query("list", "Part.SwordPart, Part[$OnFire = true]")
-- ":not(...)" and ":has(...)"
Query("not", ":not(SpotLight)")
Query("not-list", ":not(SpotLight, PointLight)")
Query("not-attribute", ":not([$OnFire])")
Query("has", ":has(SpotLight)")
Query("has-child", "Model:has(> .SwordPart)")
-- "An array of instances (empty if nothing matched the selector)"
Query("none", "#Nothing")
