-- Part as Roblox's reference states it (expected/docs_part.txt names the pages): a FormFactorPart and BasePart whose
-- Shape takes the five Enum.PartType shapes (Ball, Block, Cylinder, Wedge, CornerWedge), each read back as set
-- not counted (only type, existence, no-error or a read-back): Part.Shape
local Part = Instance.new("Part")
print("classname " .. Part.ClassName)
-- "The Part object is a type of BasePart"; it inherits FormFactorPart
print("isa " .. tostring(Part:IsA("BasePart")) .. " " .. tostring(Part:IsA("FormFactorPart")) .. " " .. tostring(Part:IsA("PVInstance")))
print("shape-type " .. typeof(Part.Shape) .. " " .. tostring(Part.Shape.EnumType == Enum.PartType))
for _, Shape in { Enum.PartType.Ball, Enum.PartType.Block, Enum.PartType.Cylinder, Enum.PartType.Wedge, Enum.PartType.CornerWedge } do
	Part.Shape = Shape
	print("shape " .. Shape.Name .. " " .. Part.Shape.Name .. " " .. P.num(Part.Shape.Value))
end
-- WedgePart and CornerWedgePart are BaseParts too (the BasePart page's list of implementations)
print("wedge-isa " .. tostring(Instance.new("WedgePart"):IsA("BasePart")) .. " " .. tostring(Instance.new("WedgePart"):IsA("FormFactorPart")))
print("cornerwedge-isa " .. tostring(Instance.new("CornerWedgePart"):IsA("BasePart")))
-- FormFactorPart "is an abstract class" (tagged NotCreatable)
print("new-formfactorpart " .. (if pcall(Instance.new, "FormFactorPart") then "ok" else "error"))
