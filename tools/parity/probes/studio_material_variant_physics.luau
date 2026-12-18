-- A part's CurrentPhysicalProperties under a MaterialVariant (no expected file: Studio records it). The reference: a variant's
-- CustomPhysicalProperties applies to parts whose material resolves to it, only when constructed with explicit values, and a
-- part's own CustomPhysicalProperties comes first. Left open, recorded here: two variants of one name, an edit to the variant
-- after a part takes it, and a part whose Material is not the variant's BaseMaterial (Plastic: a game script cannot write it).
-- Each line: density, friction, elasticity, friction weight and elasticity weight, read at once and a Heartbeat later.
-- members: MaterialVariant.CustomPhysicalProperties, BasePart.CurrentPhysicalProperties
local MaterialService = game:GetService("MaterialService")
local Heartbeat = game:GetService("RunService").Heartbeat
local function Show(Props)
	return string.format("%g %g %g %g %g", Props.Density, Props.Friction, Props.Elasticity, Props.FrictionWeight, Props.ElasticityWeight)
end
local Made = {}
local function Variant(Name, Props)
	local Item = Instance.new("MaterialVariant")
	Item.Name = Name
	if Props then
		Item.CustomPhysicalProperties = Props
	end
	Item.Parent = MaterialService
	table.insert(Made, Item)
	return Item
end
local function Part(VariantName)
	local Item = Instance.new("Part")
	Item.Anchored = true
	Item.Material = Enum.Material.Plastic
	Item.MaterialVariant = VariantName
	Item.Parent = workspace
	table.insert(Made, Item)
	return Item
end
local function Read(Label, Item)
	local Ok, Result = pcall(function()
		return Show(Item.CurrentPhysicalProperties)
	end)
	print(Label .. " " .. (if Ok then Result else "error " .. P.err(Result)))
	Heartbeat:Wait()
	Ok, Result = pcall(function()
		return Show(Item.CurrentPhysicalProperties)
	end)
	print(Label .. "-next-frame " .. (if Ok then Result else "error " .. P.err(Result)))
end

local Slick = Variant("AuditSlick", PhysicalProperties.new(0.7, 0, 0.5, 100, 1))
local Box = Part("AuditSlick")
Read("variant", Box)
Box.CustomPhysicalProperties = PhysicalProperties.new(2, 0.4, 0.2, 1, 1)
Read("own-first", Box)
Box.CustomPhysicalProperties = nil
Read("own-cleared", Box)
Variant("AuditPlain", nil)
Read("variant-not-explicit", Part("AuditPlain"))
Read("no-such-variant", Part("AuditMissing"))
Slick.CustomPhysicalProperties = PhysicalProperties.new(0.7, 0.2, 0.5, 100, 1)
Read("variant-edited", Box)
Read("new-part-after-edit", Part("AuditSlick"))
Variant("AuditSlick", PhysicalProperties.new(0.7, 0.9, 0.5, 100, 1))
Read("second-of-one-name", Box)
Read("new-part-two-of-one-name", Part("AuditSlick"))
Box.Material = Enum.Material.Wood
Read("other-material", Box)
for Index = #Made, 1, -1 do
	Made[Index]:Destroy()
end
