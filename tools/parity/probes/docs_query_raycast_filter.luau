-- RaycastParams' legacy filter (https://create.roblox.com/docs/workspace/raycasting#filter-options): FilterType Exclude and
-- Include over FilterDescendantsInstances, which act on descendants of the listed objects, and AddToFilter adding to that
-- list; RaycastFilterType's values. Two anchored boxes stacked under a downward ray, the top one inside a folder. The scene
-- is 256 studs out.
local Root = Instance.new("Folder")
Root.Name = "DocsQueryRaycastFilter"
Root.Parent = workspace
local Group = Instance.new("Folder")
Group.Name = "Group"
Group.Parent = Root
local function Box(Name, Y, Parent)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Anchored = true
	Made.Size = Vector3.new(8, 2, 8)
	Made.Position = Vector3.new(256, Y, 256)
	Made.Parent = Parent
	return Made
end
local Top = Box("Top", 40, Group)
local Bottom = Box("Bottom", 30, Root)
local function Cast(Params)
	local Result = workspace:Raycast(Vector3.new(256, 64, 256), Vector3.new(0, -64, 0), Params)
	return if Result then Result.Instance.Name else "nil"
end
local function With(FilterType, List)
	local Params = RaycastParams.new()
	Params.FilterType = FilterType
	Params.FilterDescendantsInstances = List
	return Params
end

-- docs: https://create.roblox.com/docs/reference/engine/enums/RaycastFilterType: "name: Exclude ... value: 0"
print("Exclude value", Enum.RaycastFilterType.Exclude.Value)
-- docs: https://create.roblox.com/docs/reference/engine/enums/RaycastFilterType: "name: Include ... value: 1"
print("Include value", Enum.RaycastFilterType.Include.Value)
-- docs: https://create.roblox.com/docs/workspace/raycasting#filter-options: "Exclude — Every BasePart is considered except those that are descendants of objects in the array."
print("exclude {Top}", Cast(With(Enum.RaycastFilterType.Exclude, { Top })))
print("exclude {Group}", Cast(With(Enum.RaycastFilterType.Exclude, { Group })))
print("exclude {Top, Bottom}", Cast(With(Enum.RaycastFilterType.Exclude, { Top, Bottom })))
print("exclude {Root}", Cast(With(Enum.RaycastFilterType.Exclude, { Root })))
-- docs: https://create.roblox.com/docs/workspace/raycasting#filter-options: "Include — Only BaseParts that are descendants of objects in the array are considered."
print("include {Bottom}", Cast(With(Enum.RaycastFilterType.Include, { Bottom })))
print("include {Group}", Cast(With(Enum.RaycastFilterType.Include, { Group })))
print("include {Root}", Cast(With(Enum.RaycastFilterType.Include, { Root })))
print("include {}", Cast(With(Enum.RaycastFilterType.Include, {})))

local Params = With(Enum.RaycastFilterType.Exclude, {})
Params:AddToFilter(Top)
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#AddToFilter: "Adds the instances provided to FilterDescendantsInstances."
print("AddToFilter(Top) list", #Params.FilterDescendantsInstances, Params.FilterDescendantsInstances[1] == Top)
-- docs: https://create.roblox.com/docs/workspace/raycasting#filter-options: "Exclude — Every BasePart is considered except those that are descendants of objects in the array."
print("AddToFilter(Top) cast", Cast(Params))
Params:AddToFilter({ Bottom })
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#AddToFilter: "An instance or an array containing instances to add."
print("AddToFilter({Bottom}) list", #Params.FilterDescendantsInstances)
-- docs: https://create.roblox.com/docs/workspace/raycasting#filter-options: "Exclude — Every BasePart is considered except those that are descendants of objects in the array."
print("AddToFilter({Bottom}) cast", Cast(Params))
Root:Destroy()
