-- What Roblox's reference states of RenderFidelity and SmoothingAngle written
-- (expected/docs_part_operation_conflict.txt names the page), kept apart from docs_part_operation.luau: an older
-- measurement found a game script lacks the capability to write it, so r-engine stays as it is until Studio is
-- recorded.
-- members: PartOperation.RenderFidelity, PartOperation.SmoothingAngle
local function Set(Object, Property, Value)
	pcall(function()
		(Object :: any)[Property] = Value
	end)
end
local Union = Instance.new("UnionOperation")
Set(Union, "RenderFidelity", Enum.RenderFidelity.Precise)
print("render-fidelity-precise " .. Union.RenderFidelity.Name)
Set(Union, "SmoothingAngle", 45)
print("smoothing-angle-set " .. P.num(Union.SmoothingAngle))
Set(Union, "SmoothingAngle", 30)
print("smoothing-angle-set-30 " .. P.num(Union.SmoothingAngle))
