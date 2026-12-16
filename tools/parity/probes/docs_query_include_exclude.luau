-- RaycastParams' and OverlapParams' IncludeInstances and ExcludeInstances
-- (https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#IncludeInstances): nil includes everything, an
-- empty array nothing, descendants of the listed objects count, the two mix, and an exclusion wins over an inclusion. Two
-- anchored boxes stacked under a downward ray (Raycast) and inside one query box (GetPartBoundsInBox). The scene is 256
-- studs out.
local Root = Instance.new("Folder")
Root.Name = "DocsQueryIncludeExclude"
Root.Parent = workspace
local function Box(Name, Y)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Anchored = true
	Made.Size = Vector3.new(8, 2, 8)
	Made.Position = Vector3.new(256, Y, 256)
	Made.Parent = Root
	return Made
end
local Top = Box("Top", 40)
local Bottom = Box("Bottom", 30)
local function Cast(Include, Exclude)
	local Params = RaycastParams.new()
	Params.IncludeInstances = Include
	Params.ExcludeInstances = Exclude
	local Result = workspace:Raycast(Vector3.new(256, 64, 256), Vector3.new(0, -64, 0), Params)
	return if Result then Result.Instance.Name else "nil"
end
local function Overlap(Include, Exclude)
	local Params = OverlapParams.new()
	Params.IncludeInstances = Include
	Params.ExcludeInstances = Exclude
	local Names = {}
	for _, Part in workspace:GetPartBoundsInBox(CFrame.new(256, 35, 256), Vector3.new(4, 16, 4), Params) do
		table.insert(Names, Part.Name)
	end
	table.sort(Names)
	return "[" .. table.concat(Names, " ") .. "]"
end

-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#IncludeInstances: "IncludeInstances = nil is the most permissive filter (includes everything)"
print("raycast include nil", Cast(nil, nil))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#IncludeInstances: "IncludeInstances = nil is the most permissive filter (includes everything)"
print("overlap include nil", Overlap(nil, nil))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#IncludeInstances: "IncludeInstances = {} is the most restrictive filter (includes nothing)"
print("raycast include {}", Cast({}, nil))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#IncludeInstances: "IncludeInstances = {} is the most restrictive filter (includes nothing)"
print("overlap include {}", Overlap({}, nil))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#IncludeInstances: "An optional array of instances whose descendants will be included in the query."
print("raycast include {Bottom}", Cast({ Bottom }, nil))
print("raycast include {Root}", Cast({ Root }, nil))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#IncludeInstances: "An optional array of instances whose descendants will be included in the query."
print("overlap include {Bottom}", Overlap({ Bottom }, nil))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#ExcludeInstances: "An optional array of instances whose descendants will be excluded from the query."
print("raycast exclude {Top}", Cast(nil, { Top }))
print("raycast exclude {Root}", Cast(nil, { Root }))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#ExcludeInstances: "An optional array of instances whose descendants will be excluded from the query."
print("overlap exclude {Top}", Overlap(nil, { Top }))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#ExcludeInstances: "including a large folder but excluding specific child instances"
print("raycast include {Root} exclude {Top}", Cast({ Root }, { Top }))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#ExcludeInstances: "including a large folder but excluding specific child instances"
print("overlap include {Root} exclude {Top}", Overlap({ Root }, { Top }))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#ExcludeInstances: "If an instance matches both an exclude and include filter, exclusions take priority over inclusions."
print("raycast include {Top} exclude {Top}", Cast({ Top }, { Top }))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/OverlapParams#ExcludeInstances: "If an instance matches both an exclude and include filter, exclusions take priority over inclusions."
print("overlap include {Top, Bottom} exclude {Top}", Overlap({ Top, Bottom }, { Top }))
Root:Destroy()
