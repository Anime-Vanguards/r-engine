-- PartOperation as Roblox's reference states it (expected/docs_part_operation.txt names the pages), on new empty solid
-- models: UnionOperation, IntersectOperation and NegateOperation are PartOperations (and so TriangleMeshParts and
-- BaseParts); RenderFidelity defaults to Automatic and takes Automatic and Precise, SmoothingAngle is a number of
-- degrees, UsePartColor a boolean, and TriangleCount an integer a script cannot write
-- members: PartOperation.RenderFidelity, PartOperation.TriangleCount
-- not counted (only type, existence, no-error or a read-back): PartOperation.SmoothingAngle, PartOperation.UsePartColor
-- a write a probe line reads back; a refused write leaves the old value, so only that line differs
local function Set(Object, Property, Value)
	pcall(function()
		(Object :: any)[Property] = Value
	end)
end
local Union = Instance.new("UnionOperation")
print("union-classname " .. Union.ClassName)
print("union-isa " .. tostring(Union:IsA("PartOperation")) .. " " .. tostring(Union:IsA("TriangleMeshPart")) .. " " .. tostring(Union:IsA("BasePart")))
local Intersect = Instance.new("IntersectOperation")
print("intersect-isa " .. Intersect.ClassName .. " " .. tostring(Intersect:IsA("PartOperation")))
local Negate = Instance.new("NegateOperation")
print("negate-isa " .. Negate.ClassName .. " " .. tostring(Negate:IsA("PartOperation")))

-- "The default value is Enum.RenderFidelity.Automatic"; any Enum.RenderFidelity value but Performance
for _, Operation in { Union, Intersect, Negate } do
	print("render-fidelity-default " .. Operation.ClassName .. " " .. Operation.RenderFidelity.Name)
end
Set(Union, "RenderFidelity", Enum.RenderFidelity.Precise)
print("render-fidelity-precise " .. Union.RenderFidelity.Name)
Set(Union, "RenderFidelity", Enum.RenderFidelity.Automatic)
print("render-fidelity-automatic " .. Union.RenderFidelity.Name)

-- "an angle in degrees"; "a value between 30 and 70 degrees usually produces a good result"
print("smoothing-angle-type " .. type(Union.SmoothingAngle))
Set(Union, "SmoothingAngle", 45)
print("smoothing-angle-set " .. P.num(Union.SmoothingAngle))
Set(Union, "SmoothingAngle", 30)
print("smoothing-angle-set-30 " .. P.num(Union.SmoothingAngle))

-- "The number of polygons in this solid model", an int written only by the engine
print("triangle-count-type " .. type(Union.TriangleCount))
print("triangle-count-integer " .. tostring(Union.TriangleCount == math.floor(Union.TriangleCount)))
print("triangle-count-write-fails " .. tostring(not pcall(function()
	Union.TriangleCount = 12
end)))

print("use-part-color-type " .. type(Union.UsePartColor))
Set(Union, "UsePartColor", true)
print("use-part-color-set " .. tostring(Union.UsePartColor))
Set(Union, "UsePartColor", false)
print("use-part-color-reset " .. tostring(Union.UsePartColor))
