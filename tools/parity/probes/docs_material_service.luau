-- MaterialService as Roblox's reference states it (expected/docs_material_service.txt names the pages):
-- SetBaseMaterialOverride's name read back by GetBaseMaterialOverride for that material only, and GetMaterialVariant
-- finding a MaterialVariant by name and BaseMaterial only while it is a child or descendant of MaterialService (nil
-- otherwise, or for another name or material)
-- members: MaterialService:GetBaseMaterialOverride, MaterialService:SetBaseMaterialOverride, MaterialService:GetMaterialVariant
local MaterialService = game:GetService("MaterialService")

local function check(Label, Call)
	local Ok, Result = pcall(Call)
	print(Label .. " " .. (if Ok then tostring(Result) else "error " .. P.err(Result)))
end

-- GetBaseMaterialOverride returns the "MaterialVariant name currently set as override"
check("override-type", function()
	return typeof(MaterialService:GetBaseMaterialOverride(Enum.Material.Plastic))
end)
local BrickBefore = MaterialService:GetBaseMaterialOverride(Enum.Material.Brick)
local GrassBefore = MaterialService:GetBaseMaterialOverride(Enum.Material.Grass)
check("override-set-get", function()
	MaterialService:SetBaseMaterialOverride(Enum.Material.Grass, "ProbeGrass")
	return MaterialService:GetBaseMaterialOverride(Enum.Material.Grass)
end)
check("override-other-material-unchanged", function()
	return MaterialService:GetBaseMaterialOverride(Enum.Material.Brick) == BrickBefore
end)
check("override-set-again", function()
	MaterialService:SetBaseMaterialOverride(Enum.Material.Grass, "ProbeGrass2")
	return MaterialService:GetBaseMaterialOverride(Enum.Material.Grass)
end)

-- GetMaterialVariant: "This MaterialVariant must be a descendant of MaterialService. Returns nil if no matching instance
-- exists"; "The MaterialVariant.Name and MaterialVariant.BaseMaterial are combined to work as an identifier"
local Variant = Instance.new("MaterialVariant")
Variant.Name = "ProbeVariant"
local Base = Variant.BaseMaterial
local Other = if Base == Enum.Material.Slate then Enum.Material.Wood else Enum.Material.Slate
local function find(Material, Name)
	local Found = MaterialService:GetMaterialVariant(Material, Name)
	return if Found == nil then "nil" elseif Found == Variant then "variant" else "other"
end
check("variant-unparented", function()
	return find(Base, "ProbeVariant")
end)
Variant.Parent = MaterialService
check("variant-child", function()
	return find(Base, "ProbeVariant")
end)
check("variant-wrong-name", function()
	return find(Base, "NoSuchVariant")
end)
check("variant-wrong-material", function()
	return find(Other, "ProbeVariant")
end)
-- "MaterialVariant can be child or descendant of MaterialService"
local Folder = Instance.new("Folder")
Folder.Parent = MaterialService
Variant.Parent = Folder
check("variant-descendant", function()
	return find(Base, "ProbeVariant")
end)
Variant.Parent = nil
check("variant-removed", function()
	return find(Base, "ProbeVariant")
end)
Folder:Destroy()
Variant:Destroy()
-- the Grass override as it was
MaterialService:SetBaseMaterialOverride(Enum.Material.Grass, GrassBefore)
